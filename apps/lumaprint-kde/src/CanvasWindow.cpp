#include "CanvasWindow.h"

#include "Widgets.h"

#include <QCoreApplication>
#include <QCursor>
#include <QDrag>
#include <QFontInfo>
#include <QFontMetricsF>
#include <QGuiApplication>
#include <QDropEvent>
#include <QIcon>
#include <QKeyEvent>
#include <QLoggingCategory>
#include <QMimeData>
#include <QMouseEvent>
#include <QOpenGLContext>
#include <QPainter>
#include <QPainterPath>
#include <QScopedValueRollback>
#include <QStyleHints>
#include <QSurfaceFormat>
#include <QWheelEvent>
#include <QWidget>

#include <algorithm>
#include <cmath>

#ifndef GL_RGBA16
#define GL_RGBA16 0x805B
#endif

Q_LOGGING_CATEGORY(lcCanvas, "lumaprint.canvas", QtWarningMsg)
Q_DECLARE_LOGGING_CATEGORY(lcDnd)

namespace lumaprint {

namespace {

constexpr double kMargin = 34.0;          // free space around the sheet in Fit (px)
constexpr double kZoomMin = 0.1;
constexpr double kZoomMax = 8.0;
constexpr double kWheelStep = 1.12;
constexpr double kHandleRadius = 14.0;
constexpr double kZoomPresets[] = {0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0};

double num(const QJsonObject& o, const char* key, double fallback = 0.0) {
    const QJsonValue v = o.value(QLatin1String(key));
    return v.isDouble() ? v.toDouble() : fallback;
}

QRectF mmRect(const QJsonObject& r, const QRectF& sheet, double scale) {
    return QRectF(sheet.left() + num(r, "x_mm") * scale, sheet.top() + num(r, "y_mm") * scale,
                  num(r, "width_mm") * scale, num(r, "height_mm") * scale);
}

QColor backdropColor(const QString& tone) {
    if (tone == QStringLiteral("MediumGray")) {
        return QColor(96, 98, 102);
    }
    if (tone == QStringLiteral("LightGray")) {
        return QColor(185, 187, 190);
    }
    if (tone == QStringLiteral("White")) {
        return QColor(245, 245, 247);
    }
    return QColor(34, 36, 40);
}

/// Text on the GL canvas, drawn in device pixels with a whole-pixel font size and position.
/// With a fractional scale (e.g. 1.15) the GL paint engine would otherwise place the glyphs
/// between pixels: blurred and unevenly spaced ("1 00").
void crispText(QPainter& p, qreal dpr, const QRectF& r, int flags, const QString& text, double px) {
    const QRectF lr = p.worldTransform().mapRect(r);
    const QRectF dr(std::round(lr.x() * dpr), std::round(lr.y() * dpr), std::round(lr.width() * dpr),
                    std::round(lr.height() * dpr));
    p.save();
    p.setWorldTransform(QTransform::fromScale(1.0 / dpr, 1.0 / dpr));
    QFont f = p.font();
    f.setPixelSize(std::max(1, static_cast<int>(std::lround(px * dpr))));
    p.setFont(f);
    p.drawText(dr, flags, text);
    p.restore();
}

void crispText(QPainter& p, qreal dpr, const QPointF& baseline, const QString& text, double px) {
    const QPointF lp = p.worldTransform().map(baseline);
    p.save();
    p.setWorldTransform(QTransform::fromScale(1.0 / dpr, 1.0 / dpr));
    QFont f = p.font();
    f.setPixelSize(std::max(1, static_cast<int>(std::lround(px * dpr))));
    p.setFont(f);
    p.drawText(QPointF(std::round(lp.x() * dpr), std::round(lp.y() * dpr)), text);
    p.restore();
}

/// Pixel size (logical) of the general GUI font: labels on the canvas match the rest of the window.
double uiTextPx() {
    return std::max(9, QFontInfo(QGuiApplication::font()).pixelSize());
}

/// Dashed outline; `skipCovered` leaves out edges that lie under `cover` (the photo).
void dashedRect(QPainter& p, const QRectF& r, const QColor& color, double width,
                const std::optional<QRectF>& cover = std::nullopt) {
    QPen pen(color, width, Qt::CustomDashLine);
    pen.setDashPattern({6.0 / width, 4.0 / width});
    p.setPen(pen);
    p.setBrush(Qt::NoBrush);
    const QLineF edges[4] = {
        QLineF(r.topLeft(), r.topRight()), QLineF(r.bottomLeft(), r.bottomRight()),
        QLineF(r.topLeft(), r.bottomLeft()), QLineF(r.topRight(), r.bottomRight())};
    for (const QLineF& e : edges) {
        if (cover) {
            const QRectF c = cover->adjusted(-1.5, -1.5, 1.5, 1.5);
            if (c.contains(e.p1()) && c.contains(e.p2())) {
                continue;
            }
        }
        p.drawLine(e);
    }
}

/// Corner cut marks outside `r` (lengths scale with the sheet, like the egui shell).
void cutMarks(QPainter& p, const QRectF& r, double scale) {
    const double len = std::clamp(4.0 * scale, 6.0, 18.0);
    const double gap = std::clamp(1.5 * scale, 2.0, 6.0);
    p.setPen(QPen(QColor(55, 60, 68), 1.1));
    const QPointF corners[4] = {r.topLeft(), r.topRight(), r.bottomLeft(), r.bottomRight()};
    for (int i = 0; i < 4; ++i) {
        const QPointF c = corners[i];
        const double sx = (i % 2 == 0) ? -1.0 : 1.0;
        const double sy = (i < 2) ? -1.0 : 1.0;
        p.drawLine(QPointF(c.x() + sx * gap, c.y()), QPointF(c.x() + sx * (gap + len), c.y()));
        p.drawLine(QPointF(c.x(), c.y() + sy * gap), QPointF(c.x(), c.y() + sy * (gap + len)));
    }
}

} // namespace

CanvasWindow::CanvasWindow(Bridge* bridge, const QColorSpace& space)
    : QOpenGLWindow(NoPartialUpdate), m_bridge(bridge), m_requestedSpace(space),
      m_appliedSpace(space) {
    QSurfaceFormat fmt = QSurfaceFormat::defaultFormat();
    fmt.setRedBufferSize(10);
    fmt.setGreenBufferSize(10);
    fmt.setBlueBufferSize(10);
    fmt.setAlphaBufferSize(2);
    fmt.setSamples(4);
    fmt.setSwapBehavior(QSurfaceFormat::DoubleBuffer);
    fmt.setColorSpace(space);
    setFormat(fmt);

    m_previewTimer.setSingleShot(true);
    m_previewTimer.setInterval(0);
    connect(&m_previewTimer, &QTimer::timeout, this, &CanvasWindow::renderPreviews);
    connect(this, &QWindow::screenChanged, this, [this](QScreen*) { update(); });
    m_palette = QGuiApplication::palette();
}

CanvasWindow::~CanvasWindow() {
    if (context() && isValid()) {
        makeCurrent();
        releaseTextures();
        if (m_blitter.isCreated()) {
            m_blitter.destroy();
        }
        doneCurrent();
    }
}

void CanvasWindow::setUiPalette(const QPalette& palette) {
    m_palette = palette;
    update();
}

void CanvasWindow::setPixelsPerMm(double ppm) {
    if (ppm > 0.5 && std::isfinite(ppm)) {
        m_pixelsPerMm = ppm;
        updateLayout();
        emit zoomChanged();
        update();
    }
}

// ------------------------------------------------------------------------------- model

bool CanvasWindow::overview() const {
    return m_state.value(QStringLiteral("overview")).toBool();
}

void CanvasWindow::refreshFromModel() {
    m_state = m_bridge->queryObject("state");
    m_pages = m_bridge->queryArray("pages");
    m_solved.clear();
    if (overview()) {
        for (int i = 0; i < m_pages.size(); ++i) {
            m_solved.insert(i, m_bridge->queryObject("solved", QJsonObject{{QStringLiteral("page"), i}}));
        }
    } else {
        const int page = m_state.value(QStringLiteral("active_page")).toInt();
        m_solved.insert(page, m_bridge->queryObject("solved", QJsonObject{{QStringLiteral("page"), page}}));
    }
    updateLayout();
    schedulePreview();
    update();
}

QSizeF CanvasWindow::paperSize(int page) const {
    const QJsonObject paper = m_solved.value(page).value(QStringLiteral("paper_size_mm")).toObject();
    return QSizeF(std::max(10.0, num(paper, "width_mm", 210.0)),
                  std::max(10.0, num(paper, "height_mm", 297.0)));
}

// ------------------------------------------------------------------------------- layout

void CanvasWindow::updateLayout() {
    if (overview()) {
        layoutOverview();
    } else {
        layoutSingle();
    }
}

void CanvasWindow::layoutSingle() {
    const int page = m_state.value(QStringLiteral("active_page")).toInt();
    const QSizeF mm = paperSize(page);
    const QRectF area(0, 0, width(), height());
    const QRectF inner = area.adjusted(kMargin, kMargin, -kMargin, -kMargin);
    m_fitScale = std::max(0.05, std::min(inner.width() / mm.width(), inner.height() / mm.height()));
    m_scale = m_fit ? m_fitScale : m_realFactor * m_pixelsPerMm;
    const QSizeF size(mm.width() * m_scale, mm.height() * m_scale);
    const double overX = size.width() - inner.width();
    const double overY = size.height() - inner.height();
    auto clampPan = [](double pan, double over) {
        return over <= 0.5 ? 0.0 : std::clamp(pan, -over * 0.5, over * 0.5);
    };
    m_pan = QPointF(clampPan(m_pan.x(), overX), clampPan(m_pan.y(), overY));
    const QPointF c = area.center() + m_pan;
    m_sheetRect = QRectF(c.x() - size.width() / 2.0, c.y() - size.height() / 2.0, size.width(),
                         size.height());
}

void CanvasWindow::layoutOverview() {
    m_cards.clear();
    const double availW = std::max(260.0, width() - 24.0);
    const double targetColW = std::clamp(320.0 * m_overviewZoom, 180.0, 680.0);
    const int cols = std::clamp(static_cast<int>(std::floor(availW / targetColW)), 1, 5);
    const double cardW = std::clamp((availW - (cols - 1) * 18.0) / cols, 160.0, 720.0);
    const double cardH = std::round(cardW * 0.82);
    const int total = static_cast<int>(m_pages.size());
    double y = 12.0 - m_overviewScroll;
    for (int i = 0; i <= total; ++i) {
        const int col = i % cols;
        if (i > 0 && col == 0) {
            y += cardH + 16.0;
        }
        const QRectF card(12.0 + col * (cardW + 18.0), y, cardW, cardH);
        if (i == total) {
            m_addCard = card;
            break;
        }
        const QSizeF mm = paperSize(i);
        const QRectF inner(card.left() + 12.0, card.top() + 28.0, card.width() - 24.0,
                           card.height() - 38.0);
        const double scale = std::min(inner.width() / mm.width(), inner.height() / mm.height());
        const QSizeF size(mm.width() * scale, mm.height() * scale);
        const QRectF sheet(inner.center().x() - size.width() / 2.0,
                           inner.center().y() - size.height() / 2.0, size.width(), size.height());
        m_cards.append(Card{i, card, sheet, scale});
    }
    m_overviewContentHeight = (y + m_overviewScroll) + cardH + 16.0;
    const double maxScroll = std::max(0.0, m_overviewContentHeight - height());
    if (m_overviewScroll > maxScroll) {
        m_overviewScroll = maxScroll;
        layoutOverview();
    }
}

// ------------------------------------------------------------------------------- zoom

double CanvasWindow::realFactor() const {
    return m_scale / std::max(0.01, m_pixelsPerMm);
}

QString CanvasWindow::zoomLabel() const {
    const QString percent = QStringLiteral("%1 %").arg(qRound(realFactor() * 100.0));
    return m_fit ? QStringLiteral("%1 (%2)").arg(T("Fit"), percent) : percent;
}

void CanvasWindow::setRealFactorAt(double factor, std::optional<QPointF> anchor) {
    const double oldScale = m_scale;
    const double fit = m_fitScale / std::max(0.01, m_pixelsPerMm);
    factor = std::clamp(factor, std::min(kZoomMin, fit * 0.5), std::max(kZoomMax, fit * 4.0));
    m_fit = false;
    m_realFactor = factor;
    const double newScale = factor * m_pixelsPerMm;
    if (!m_sheetRect.isEmpty() && oldScale > 0.0) {
        const QPointF a = anchor.value_or(QPointF(width() / 2.0, height() / 2.0));
        const QPointF rel = (a - m_sheetRect.center()) / oldScale;
        const QPointF newCenter = a - rel * newScale;
        m_pan = newCenter - QPointF(width() / 2.0, height() / 2.0);
    }
    updateLayout();
    schedulePreview();
    emit zoomChanged();
    update();
}

void CanvasWindow::setRealFactor(double factor) {
    setRealFactorAt(factor, std::nullopt);
}

void CanvasWindow::zoomIn() {
    if (overview()) {
        m_overviewZoom = std::clamp(m_overviewZoom + 0.15, 0.4, 2.5);
        updateLayout();
        update();
        return;
    }
    const double cur = realFactor();
    double next = kZoomMax;
    for (double p : kZoomPresets) {
        if (p > cur * 1.01) {
            next = p;
            break;
        }
    }
    setRealFactor(next);
}

void CanvasWindow::zoomOut() {
    if (overview()) {
        m_overviewZoom = std::clamp(m_overviewZoom - 0.15, 0.4, 2.5);
        updateLayout();
        update();
        return;
    }
    const double cur = realFactor();
    double next = kZoomMin;
    for (auto it = std::rbegin(kZoomPresets); it != std::rend(kZoomPresets); ++it) {
        if (*it < cur * 0.99) {
            next = *it;
            break;
        }
    }
    setRealFactor(next);
}

void CanvasWindow::fitToWindow() {
    if (overview()) {
        m_overviewZoom = 1.0;
        updateLayout();
        update();
        return;
    }
    m_fit = true;
    m_pan = QPointF();
    updateLayout();
    schedulePreview();
    emit zoomChanged();
    update();
}

void CanvasWindow::actualSize() {
    setRealFactor(1.0);
}

// ------------------------------------------------------------------------------- previews

void CanvasWindow::schedulePreview() {
    if (!m_previewTimer.isActive()) {
        m_previewTimer.start();
    }
}

void CanvasWindow::renderPreviews() {
    if (!m_glReady || !isExposed()) {
        return;
    }
    const quint64 key = m_bridge->query("render_key").toString().toULongLong();
    makeCurrent();
    if (overview()) {
        for (const Card& c : std::as_const(m_cards)) {
            const QSizeF mm = paperSize(c.page);
            const double longMm = std::max({mm.width(), mm.height(), 25.4});
            const int dpi = std::clamp(static_cast<int>(std::lround(720.0 * 25.4 / longMm)), 48, 300);
            SheetTexture& t = m_textures[c.page];
            if (t.tex != 0 && t.generation == key && t.dpi >= dpi) {
                continue;
            }
            const QImage img = m_bridge->renderSheet(c.page, dpi);
            uploadTexture(t, img);
            t.generation = key;
            t.dpi = dpi;
        }
    } else {
        const int page = m_state.value(QStringLiteral("active_page")).toInt();
        const QSizeF mm = paperSize(page);
        const double longMm = std::max({mm.width(), mm.height(), 25.4});
        const double rel = m_scale / std::max(0.01, m_fitScale);
        const double maxSide = std::clamp(m_maxTextureSize - 32, 1024, 4096);
        const double target =
            std::min(std::clamp(1800.0 * std::max(rel, 1.0) * devicePixelRatio(), 1600.0, 2800.0 * devicePixelRatio()),
                     maxSide);
        const int dpi = std::clamp(static_cast<int>(std::floor(target * 25.4 / longMm)), 72, 600);
        SheetTexture& t = m_textures[page];
        const bool stale = t.tex == 0 || t.generation != key;
        if (stale || dpi > t.dpi + 16) {
            const QImage img = m_bridge->renderSheet(page, dpi);
            uploadTexture(t, img);
            t.generation = key;
            t.dpi = dpi;
        }
    }
    // Drop textures of sheets that no longer exist.
    for (auto it = m_textures.begin(); it != m_textures.end();) {
        if (it.key() >= m_pages.size()) {
            if (it->tex != 0) {
                glDeleteTextures(1, &it->tex);
            }
            it = m_textures.erase(it);
        } else {
            ++it;
        }
    }
    doneCurrent();
    update();
}

void CanvasWindow::uploadTexture(SheetTexture& slot, const QImage& image) {
    if (image.isNull()) {
        qCWarning(lcCanvas) << "empty sheet preview";
        return;
    }
    qCInfo(lcCanvas) << "upload" << image.width() << "x" << image.height() << image.format();
    if (slot.tex == 0) {
        glGenTextures(1, &slot.tex);
    }
    glBindTexture(GL_TEXTURE_2D, slot.tex);
    glPixelStorei(GL_UNPACK_ALIGNMENT, 1);
    if (image.format() == QImage::Format_RGBA64) {
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA16, image.width(), image.height(), 0, GL_RGBA,
                     GL_UNSIGNED_SHORT, image.constBits());
    } else {
        const QImage rgba = image.convertToFormat(QImage::Format_RGBA8888);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8, rgba.width(), rgba.height(), 0, GL_RGBA,
                     GL_UNSIGNED_BYTE, rgba.constBits());
    }
    glGenerateMipmap(GL_TEXTURE_2D);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR_MIPMAP_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_CLAMP_TO_EDGE);
    glBindTexture(GL_TEXTURE_2D, 0);
    slot.width = image.width();
    slot.height = image.height();
}

void CanvasWindow::releaseTextures() {
    for (SheetTexture& t : m_textures) {
        if (t.tex != 0) {
            glDeleteTextures(1, &t.tex);
        }
    }
    m_textures.clear();
}

// ------------------------------------------------------------------------------- GL

void CanvasWindow::initializeGL() {
    initializeOpenGLFunctions();
    GLint maxTex = 4096;
    glGetIntegerv(GL_MAX_TEXTURE_SIZE, &maxTex);
    m_maxTextureSize = std::max(1024, static_cast<int>(maxTex));
    m_glReady = m_blitter.create();
    // The colour space the platform window got. Qt's Wayland plugin applies it to the surface
    // through wp_color_manager_v1; the GL context format always reports sRGB, so it is no
    // help here. Whether the compositor supports the space is checked by the main window
    // against the Wayland probe.
    m_appliedSpace = format().colorSpace();
    if (!m_appliedSpace.isValid()) {
        m_appliedSpace = QColorSpace(QColorSpace::SRgb);
    }
    if (context()) {
        const QSurfaceFormat f = context()->format();
        qCInfo(lcCanvas) << "GL" << f.majorVersion() << f.minorVersion() << "rgba bits" << f.redBufferSize()
                         << f.greenBufferSize() << f.blueBufferSize() << f.alphaBufferSize() << "samples"
                         << f.samples() << "requested space" << m_requestedSpace.description()
                         << "window space" << m_appliedSpace.description() << "max texture"
                         << m_maxTextureSize;
    }
    emit surfaceColorSpaceKnown(m_appliedSpace);
    schedulePreview();
}

void CanvasWindow::drawSheetImage(const SheetTexture& tex, const QRectF& rect) {
    if (!m_blitter.isCreated() || tex.tex == 0) {
        return;
    }
    const qreal dpr = devicePixelRatio();
    const QRect viewport(0, 0, qRound(width() * dpr), qRound(height() * dpr));
    const QRect target(qRound(rect.left() * dpr), qRound(rect.top() * dpr),
                       qRound(rect.width() * dpr), qRound(rect.height() * dpr));
    m_blitter.bind();
    m_blitter.blit(tex.tex, QOpenGLTextureBlitter::targetTransform(target, viewport),
                   QOpenGLTextureBlitter::OriginTopLeft);
    m_blitter.release();
}

void CanvasWindow::requestSnapshot(const QString& path) {
    m_snapshotPath = path;
    update();
}

void CanvasWindow::paintGL() {
    paintScene();
    if (!m_noticeText.isEmpty()) {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing);
        paintNotice(p);
    }
    if (!m_snapshotPath.isEmpty()) {
        const qreal dpr = devicePixelRatio();
        const int w = qRound(width() * dpr);
        const int h = qRound(height() * dpr);
        QImage img(w, h, QImage::Format_RGBA8888);
        glPixelStorei(GL_PACK_ALIGNMENT, 1);
        glReadPixels(0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, img.bits());
        img.flipped(Qt::Vertical).save(m_snapshotPath);
        qCInfo(lcCanvas) << "snapshot" << m_snapshotPath;
        m_snapshotPath.clear();
    }
}

void CanvasWindow::showNotice(bool error, const QString& text, const QColor& accent) {
    m_noticeError = error;
    m_noticeText = text;
    m_noticeAccent = accent;
    update();
}

void CanvasWindow::hideNotice() {
    m_noticeText.clear();
    m_noticeRect = QRectF();
    update();
}

void CanvasWindow::paintNotice(QPainter& p) {
    const double margin = 12.0;
    const double pad = 8.0;
    const double iconSize = 22.0;
    const double width = std::min(this->width() - 2 * margin, 760.0);
    if (width < 120.0) {
        return;
    }
    const double px = uiTextPx();
    QFont f = p.font();
    f.setPixelSize(static_cast<int>(std::lround(px)));
    const double textWidth = width - 2 * pad - 2 * (iconSize + pad);
    const QRectF textBounds = QFontMetricsF(f).boundingRect(QRectF(0, 0, textWidth, 10000),
                                                            Qt::TextWordWrap, m_noticeText);
    const double height = std::max(iconSize, textBounds.height()) + 2 * pad;
    m_noticeRect = QRectF(std::round((this->width() - width) / 2), margin, std::round(width), std::round(height));

    // KMessageWidget: the type colour as a frame over a lightly tinted window background.
    const QColor base = m_palette.color(QPalette::Window);
    const QColor tint((base.red() * 4 + m_noticeAccent.red()) / 5, (base.green() * 4 + m_noticeAccent.green()) / 5,
                      (base.blue() * 4 + m_noticeAccent.blue()) / 5);
    p.setPen(QPen(m_noticeAccent, 1.0));
    p.setBrush(tint);
    p.drawRoundedRect(m_noticeRect.adjusted(0.5, 0.5, -0.5, -0.5), 4, 4);

    const qreal dpr = devicePixelRatio();
    const QIcon icon = QIcon::fromTheme(m_noticeError ? QStringLiteral("dialog-error")
                                                      : QStringLiteral("dialog-information"));
    const QRectF iconR(m_noticeRect.left() + pad, m_noticeRect.top() + (height - iconSize) / 2, iconSize, iconSize);
    p.drawPixmap(iconR.topLeft(), icon.pixmap(QSize(iconSize, iconSize), dpr));
    const QIcon close = QIcon::fromTheme(QStringLiteral("dialog-close"));
    const QRectF closeR(m_noticeRect.right() - pad - iconSize, iconR.top(), iconSize, iconSize);
    p.drawPixmap(closeR.topLeft(), close.pixmap(QSize(iconSize, iconSize), dpr));

    p.setPen(m_palette.color(QPalette::WindowText));
    crispText(p, dpr, QRectF(iconR.right() + pad, m_noticeRect.top() + pad, textWidth, height - 2 * pad),
              Qt::AlignVCenter | Qt::AlignLeft | Qt::TextWordWrap, m_noticeText, px);
}

void CanvasWindow::paintScene() {
    const QColor backdrop =
        backdropColor(m_state.value(QStringLiteral("canvas_backdrop")).toString());
    glClearColor(backdrop.redF(), backdrop.greenF(), backdrop.blueF(), 1.0f);
    glClear(GL_COLOR_BUFFER_BIT);

    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing);
    const int activePage = m_state.value(QStringLiteral("active_page")).toInt();
    const QColor highlight = m_palette.color(QPalette::Highlight);

    if (!overview()) {
        if (m_sheetRect.isEmpty()) {
            return;
        }
        p.fillRect(m_sheetRect.translated(5, 6), QColor(0, 0, 0, 110));
        p.fillRect(m_sheetRect, Qt::white);
        const auto it = m_textures.constFind(activePage);
        if (it != m_textures.constEnd() && it->tex != 0) {
            p.beginNativePainting();
            drawSheetImage(*it, m_sheetRect);
            p.endNativePainting();
        }
        const QSizeF mm = paperSize(activePage);
        if (m_state.value(QStringLiteral("show_rulers")).toBool()) {
            paintRulers(p, m_sheetRect, mm.width(), mm.height(), m_scale);
        }
        paintOverlays(p, activePage, m_sheetRect, m_scale, m_solved.value(activePage));
        const QJsonObject strip = m_state.value(QStringLiteral("test_strip")).toObject();
        if (strip.value(QStringLiteral("enabled")).toBool()) {
            const QJsonArray n = strip.value(QStringLiteral("norm_rect")).toArray();
            const QRectF ts(m_sheetRect.left() + n.at(0).toDouble() * m_sheetRect.width(),
                            m_sheetRect.top() + n.at(1).toDouble() * m_sheetRect.height(),
                            n.at(2).toDouble() * m_sheetRect.width(),
                            n.at(3).toDouble() * m_sheetRect.height());
            const QColor green(50, 230, 110);
            p.setPen(QPen(green, 2.0));
            p.setBrush(Qt::NoBrush);
            p.drawRect(ts);
            crispText(p, devicePixelRatio(), ts.topLeft() + QPointF(4, 13), T("1:1 TEST STRIP"),
                      uiTextPx() - 1);
        }
        return;
    }

    // Overview: one card per sheet plus the "new sheet" card.
    const QColor cardBg = m_palette.color(QPalette::Window);
    const QColor text = m_palette.color(QPalette::WindowText);
    const double capPx = uiTextPx();
    const qreal dpr = devicePixelRatio();
    for (const Card& c : std::as_const(m_cards)) {
        if (c.card.bottom() < 0 || c.card.top() > height()) {
            continue;
        }
        const bool active = c.page == activePage;
        QPainterPath path;
        path.addRoundedRect(c.card, 6, 6);
        p.fillPath(path, cardBg);
        p.setPen(active ? QPen(highlight, 2.0) : QPen(m_palette.color(QPalette::Mid), 1.0));
        p.drawPath(path);
        p.setPen(active ? highlight : text);
        const QString caption =
            m_pages.at(c.page).toObject().value(QStringLiteral("overview_caption")).toString();
        crispText(p, dpr, QRectF(c.card.left() + 10, c.card.top() + 4, c.card.width() - 20, 22),
                  Qt::AlignLeft | Qt::AlignVCenter, caption, capPx);
        p.fillRect(c.sheet, Qt::white);
        const auto it = m_textures.constFind(c.page);
        if (it != m_textures.constEnd() && it->tex != 0) {
            p.beginNativePainting();
            drawSheetImage(*it, c.sheet);
            p.endNativePainting();
        }
        paintOverlays(p, c.page, c.sheet, c.scale, m_solved.value(c.page));
    }
    if (!m_addCard.isEmpty()) {
        QPainterPath path;
        path.addRoundedRect(m_addCard, 6, 6);
        QColor bg = cardBg;
        bg.setAlphaF(0.55);
        p.fillPath(path, bg);
        dashedRect(p, m_addCard.adjusted(6, 6, -6, -6), m_palette.color(QPalette::Mid), 1.5);
        const bool hot = m_dropKind == QStringLiteral("image") && m_addCard.contains(m_dropPos);
        p.setPen(hot ? highlight : m_palette.color(QPalette::PlaceholderText));
        crispText(p, dpr, m_addCard, Qt::AlignCenter, T("+ New sheet\n(click or drag an image here)"),
                  capPx);
    }
}

void CanvasWindow::paintRulers(QPainter& p, const QRectF& sheet, double wMm, double hMm,
                               double scale) {
    const bool inch = m_state.value(QStringLiteral("display_unit")).toString() == QStringLiteral("Inch");
    const double step = inch ? 25.4 : 20.0;
    const QColor col = backdropColor(m_state.value(QStringLiteral("canvas_backdrop")).toString())
                               .lightness() > 128
                           ? QColor(70, 74, 80)
                           : QColor(170, 175, 182);
    const qreal dpr = devicePixelRatio();
    const double px = std::max(9.0, uiTextPx() - 2.0);
    p.setPen(QPen(col, 1.0));
    crispText(p, dpr, QRectF(sheet.left() - 40, sheet.top() - 18, 36, 14), Qt::AlignRight | Qt::AlignTop,
              inch ? QStringLiteral("in") : QStringLiteral("mm"), px);
    for (double x = 0.0; x <= wMm + 0.01; x += step) {
        const double sx = sheet.left() + x * scale;
        p.drawLine(QPointF(sx, sheet.top() - 14), QPointF(sx, sheet.top() - 3));
        crispText(p, dpr, QPointF(sx + 2, sheet.top() - 6), QString::number(qRound(inch ? x / 25.4 : x)),
                  px);
    }
    for (double y = 0.0; y <= hMm + 0.01; y += step) {
        const double sy = sheet.top() + y * scale;
        p.drawLine(QPointF(sheet.left() - 14, sy), QPointF(sheet.left() - 3, sy));
        crispText(p, dpr, QRectF(sheet.left() - 52, sy - 7, 36, 14), Qt::AlignRight | Qt::AlignVCenter,
                  QString::number(qRound(inch ? y / 25.4 : y)), px);
    }
}

void CanvasWindow::paintOverlays(QPainter& p, int page, const QRectF& sheet, double scale,
                                 const QJsonObject& solved) {
    const int activePage = m_state.value(QStringLiteral("active_page")).toInt();
    const int activeSlot = m_state.value(QStringLiteral("active_slot")).toInt();
    const bool slotSelected = m_state.value(QStringLiteral("slot_selected")).toBool();
    const bool guides = m_state.value(QStringLiteral("show_slot_guides")).toBool();
    const QColor highlight = m_palette.color(QPalette::Highlight);

    const QJsonObject gw = solved.value(QStringLiteral("gallery_wrap")).toObject();
    if (!gw.isEmpty()) {
        p.setBrush(Qt::NoBrush);
        p.setPen(QPen(QColor(0, 165, 255), 1.5));
        p.drawRect(mmRect(gw.value(QStringLiteral("front_canvas_rect_mm")).toObject(), sheet, scale));
        p.setPen(QPen(QColor(255, 160, 0), 1.0));
        p.drawRect(mmRect(gw.value(QStringLiteral("side_fold_rect_mm")).toObject(), sheet, scale));
    }

    const QJsonArray slotList = solved.value(QStringLiteral("slots")).toArray();
    for (const QJsonValue& sv : slotList) {
        const QJsonObject slot = sv.toObject();
        const int index = slot.value(QStringLiteral("slot_index")).toInt();
        const bool hasImage = !slot.value(QStringLiteral("assigned_image_id")).isNull();
        const QRectF slotR = mmRect(slot.value(QStringLiteral("slot_rect_mm")).toObject(), sheet, scale);
        const QRectF imgR = mmRect(slot.value(QStringLiteral("image_draw_rect_mm")).toObject(), sheet, scale);
        const bool isActive = page == activePage && index == activeSlot;

        if (guides) {
            const QColor gc = (isActive && slotSelected && !hasImage) ? QColor(0, 130, 230)
                                                                     : QColor(180, 185, 192);
            dashedRect(p, slotR.adjusted(1, 1, -1, -1), gc, 1.1,
                       hasImage ? std::optional<QRectF>(imgR) : std::nullopt);
        }
        if (slot.value(QStringLiteral("cut_marks")).toBool()) {
            cutMarks(p, hasImage ? imgR : slotR, scale);
        }
        const QString caption = slot.value(QStringLiteral("caption_text")).toString();
        if (!caption.isEmpty()) {
            const double capY = std::min(imgR.bottom() + 1.5 * scale, slotR.bottom() - 4.0);
            p.setPen(QColor(50, 54, 62));
            crispText(p, devicePixelRatio(), QRectF(slotR.left(), capY, slotR.width(), 40),
                      Qt::AlignHCenter | Qt::AlignTop, caption, std::clamp(2.5 * scale, 8.5, 13.0));
        }
        if (!hasImage && guides && slotR.width() > 54 && slotR.height() > 28) {
            const QJsonObject r = slot.value(QStringLiteral("slot_rect_mm")).toObject();
            const QString hint =
                slotR.width() > 110
                    ? Tf("+ Drag an image here\n({width} × {height} mm)",
                         {{"width", QString::number(qRound(num(r, "width_mm")))},
                          {"height", QString::number(qRound(num(r, "height_mm")))}})
                    : Tf("Slot {slot}", {{"slot", QString::number(index + 1)}});
            p.setPen(QColor(105, 111, 121));
            crispText(p, devicePixelRatio(), slotR, Qt::AlignCenter, hint, uiTextPx());
        }
        if (isActive && slotSelected && hasImage) {
            p.setBrush(Qt::NoBrush);
            p.setPen(QPen(highlight, 1.5));
            p.drawRect(imgR);
            const bool shift = QGuiApplication::queryKeyboardModifiers() & Qt::ShiftModifier;
            const QJsonObject vis = m_bridge->canvasEvent(
                QJsonObject{{QStringLiteral("type"), QStringLiteral("handles")},
                            {QStringLiteral("page"), page},
                            {QStringLiteral("slot"), index},
                            {QStringLiteral("shift"), shift}});
            if (vis.value(QStringLiteral("visible")).toBool()) {
                const QPointF hover = mapFromGlobal(QCursor::pos());
                const QPointF pts[8] = {imgR.topLeft(), imgR.topRight(), imgR.bottomLeft(),
                                        imgR.bottomRight(), QPointF(imgR.center().x(), imgR.top()),
                                        QPointF(imgR.center().x(), imgR.bottom()),
                                        QPointF(imgR.left(), imgR.center().y()),
                                        QPointF(imgR.right(), imgR.center().y())};
                for (const QPointF& hp : pts) {
                    const bool hot = QLineF(hover, hp).length() <= kHandleRadius;
                    const double sz = hot ? 11.0 : 9.0;
                    const QRectF hr(hp.x() - sz / 2, hp.y() - sz / 2, sz, sz);
                    p.setPen(QPen(hot ? Qt::white : highlight, 1.8));
                    p.setBrush(hot ? highlight : QColor(Qt::white));
                    p.drawRoundedRect(hr, 2, 2);
                }
                p.setBrush(Qt::NoBrush);
            }
        }
        if (!m_dropKind.isEmpty() && slotR.contains(m_dropPos)) {
            QColor c;
            if (m_dropKind == QStringLiteral("image") || m_dropKind == QStringLiteral("files")) {
                c = QColor(0, 145, 255);
            } else if (m_dropKind == QStringLiteral("slot") &&
                       !(m_dropSrcPage == page && m_dropSrcSlot == index)) {
                c = QColor(60, 200, 120);
            }
            if (c.isValid()) {
                QColor fill = c;
                fill.setAlpha(45);
                p.fillRect(slotR, fill);
                p.setPen(QPen(c, 2.5));
                p.setBrush(Qt::NoBrush);
                p.drawRect(slotR);
            }
        }
    }
}

// ------------------------------------------------------------------------------- hit tests

const CanvasWindow::Card* CanvasWindow::cardAt(const QPointF& pos) const {
    for (const Card& c : m_cards) {
        if (c.card.contains(pos)) {
            return &c;
        }
    }
    return nullptr;
}

std::optional<SheetPoint> CanvasWindow::sheetPointAt(const QPointF& pos) const {
    if (!overview()) {
        if (m_scale <= 0.0) {
            return std::nullopt;
        }
        return SheetPoint{m_state.value(QStringLiteral("active_page")).toInt(),
                          (pos.x() - m_sheetRect.left()) / m_scale,
                          (pos.y() - m_sheetRect.top()) / m_scale};
    }
    const Card* c = cardAt(pos);
    if (!c || c->scale <= 0.0) {
        return std::nullopt;
    }
    return SheetPoint{c->page, (pos.x() - c->sheet.left()) / c->scale,
                      (pos.y() - c->sheet.top()) / c->scale};
}

bool CanvasWindow::isOnAddCard(const QPointF& pos) const {
    return overview() && m_addCard.contains(pos);
}

void CanvasWindow::setDropHover(const QString& kind, const QPointF& pos, int srcPage, int srcSlot) {
    m_dropKind = kind;
    m_dropPos = pos;
    m_dropSrcPage = srcPage;
    m_dropSrcSlot = srcSlot;
    update();
}

double CanvasWindow::mmPerPx(int page) const {
    if (!overview()) {
        return 1.0 / std::max(0.01, m_scale);
    }
    for (const Card& c : m_cards) {
        if (c.page == page) {
            return 1.0 / std::max(0.01, c.scale);
        }
    }
    return 1.0;
}

QJsonObject CanvasWindow::pointerEvent(const char* type, const SheetPoint& sp,
                                       Qt::KeyboardModifiers mods, double delta) {
    return m_bridge->canvasEvent(QJsonObject{
        {QStringLiteral("type"), QString::fromLatin1(type)},
        {QStringLiteral("page"), sp.page},
        {QStringLiteral("x"), sp.xMm},
        {QStringLiteral("y"), sp.yMm},
        {QStringLiteral("mm_per_px"), mmPerPx(sp.page)},
        {QStringLiteral("shift"), bool(mods & Qt::ShiftModifier)},
        {QStringLiteral("alt"), bool(mods & Qt::AltModifier)},
        {QStringLiteral("ctrl"), bool(mods & Qt::ControlModifier)},
        {QStringLiteral("delta"), delta}});
}

void CanvasWindow::applyCursor(const QString& name) {
    if (name == m_cursorName) {
        return;
    }
    m_cursorName = name;
    Qt::CursorShape shape = Qt::ArrowCursor;
    if (name == QStringLiteral("move") || name == QStringLiteral("grab")) {
        shape = Qt::OpenHandCursor;
    } else if (name == QStringLiteral("grabbing")) {
        shape = Qt::ClosedHandCursor;
    } else if (name == QStringLiteral("ns")) {
        shape = Qt::SizeVerCursor;
    } else if (name == QStringLiteral("ew")) {
        shape = Qt::SizeHorCursor;
    } else if (name == QStringLiteral("nwse")) {
        shape = Qt::SizeFDiagCursor;
    } else if (name == QStringLiteral("nesw")) {
        shape = Qt::SizeBDiagCursor;
    }
    setCursor(shape);
}

// ------------------------------------------------------------------------------- events

bool CanvasWindow::forwardDrag(QEvent* ev) {
    // The canvas is a native window: drags over it never reach the main window on their own.
    // Moving a dock (Qt uses a platform drag for that on Wayland) needs those events to show
    // and choose the drop area below or beside the canvas.
    if (!m_dragFallback || m_forwardingDrag) {
        ev->ignore();
        return false;
    }
    const QScopedValueRollback guard(m_forwardingDrag, true);
    if (ev->type() == QEvent::DragLeave) {
        QDragLeaveEvent leave;
        QCoreApplication::sendEvent(m_dragFallback, &leave);
        return true;
    }
    auto* de = static_cast<QDropEvent*>(ev);
    const QPointF pos = m_dragFallback->mapFromGlobal(mapToGlobal(de->position()));
    if (ev->type() == QEvent::Drop) {
        QDropEvent drop(pos, de->possibleActions(), de->mimeData(), de->buttons(), de->modifiers());
        QCoreApplication::sendEvent(m_dragFallback, &drop);
        de->setAccepted(drop.isAccepted());
        return true;
    }
    if (ev->type() == QEvent::DragEnter) {
        // QApplication delivers DragMove and Drop only to the widget that accepted DragEnter
        // (QDragManager's current target), so the main window must see the enter first.
        QDragEnterEvent enter(pos, de->possibleActions(), de->mimeData(), de->buttons(),
                              de->modifiers());
        enter.setAccepted(false);
        QCoreApplication::sendEvent(m_dragFallback, &enter);
        qCDebug(lcDnd) << "canvas forwards enter, accepted" << enter.isAccepted();
        if (!enter.isAccepted()) {
            de->ignore();
            return true;
        }
    }
    QDragMoveEvent move(pos, de->possibleActions(), de->mimeData(), de->buttons(), de->modifiers());
    move.setAccepted(false);
    QCoreApplication::sendEvent(m_dragFallback, &move);
    if (move.isAccepted()) {
        de->acceptProposedAction();
    } else if (ev->type() == QEvent::DragEnter) {
        // Keep receiving moves: the main window decides per position.
        de->acceptProposedAction();
    } else {
        de->ignore();
    }
    return true;
}

bool CanvasWindow::handleDragEvent(QEvent* ev, bool forward) {
    if (ev->type() == QEvent::DragLeave) {
        setDropHover(QString(), QPointF());
        if (forward) {
            forwardDrag(ev);
        }
        return forward;
    }
    auto* de = static_cast<QDropEvent*>(ev);
    const QPointF pos = de->position();
    const QJsonObject payload = payloadFromMime(de->mimeData());
    const QStringList files = localPathsFromMime(de->mimeData());
    QString kind;
    int srcPage = -1;
    int srcSlot = -1;
    if (payload.contains(QStringLiteral("PoolImage"))) {
        kind = QStringLiteral("image");
    } else if (payload.contains(QStringLiteral("PageSlot"))) {
        kind = QStringLiteral("slot");
        const QJsonObject ps = payload.value(QStringLiteral("PageSlot")).toObject();
        srcPage = ps.value(QStringLiteral("page_index")).toInt(-1);
        srcSlot = ps.value(QStringLiteral("slot_index")).toInt(-1);
    } else if (!files.isEmpty()) {
        kind = QStringLiteral("files");
    } else if (forward) {
        return forwardDrag(ev);
    } else {
        ev->ignore();
        return false;
    }
    const auto sp = sheetPointAt(pos);
    const bool onAdd = isOnAddCard(pos);
    const bool accept = !kind.isEmpty() && (sp.has_value() || (onAdd && kind != QStringLiteral("slot")));
    if (ev->type() != QEvent::Drop) {
        setDropHover(accept ? kind : QString(), pos, srcPage, srcSlot);
        if (accept) {
            de->acceptProposedAction();
        } else {
            de->ignore();
        }
        return true;
    }
    setDropHover(QString(), QPointF());
    if (!accept) {
        de->ignore();
        return true;
    }
    de->acceptProposedAction();
    if (kind == QStringLiteral("files")) {
        if (onAdd) {
            emit filesDropped(files, -1, -1);
            return true;
        }
        const QJsonValue slot = pointerEvent("drop_slot", *sp, Qt::NoModifier).value(QStringLiteral("slot"));
        emit filesDropped(files, sp->page, slot.isDouble() ? slot.toInt() : -1);
        return true;
    }
    const QJsonValue target =
        onAdd ? QJsonValue(QStringLiteral("NewPageCard"))
              : QJsonValue(QJsonObject{{QStringLiteral("Canvas"),
                                        QJsonObject{{QStringLiteral("page_index"), sp->page},
                                                    {QStringLiteral("x_mm"), sp->xMm},
                                                    {QStringLiteral("y_mm"), sp->yMm}}}});
    m_bridge->action("Drop", QJsonObject{{QStringLiteral("payload"), payload},
                                         {QStringLiteral("target"), target},
                                         {QStringLiteral("alt"), bool(de->modifiers() & Qt::AltModifier)}});
    return true;
}

bool CanvasWindow::event(QEvent* ev) {
    switch (ev->type()) {
    case QEvent::DragEnter:
    case QEvent::DragMove:
    case QEvent::DragLeave:
    case QEvent::Drop:
        return handleDragEvent(ev);
    case QEvent::Resize:
    case QEvent::DevicePixelRatioChange:
        updateLayout();
        schedulePreview();
        break;
    case QEvent::Expose:
        schedulePreview();
        break;
    case QEvent::Leave:
        applyCursor(QString());
        break;
    default:
        break;
    }
    return QOpenGLWindow::event(ev);
}

void CanvasWindow::mousePressEvent(QMouseEvent* event) {
    const QPointF pos = event->position();
    if (!m_noticeText.isEmpty() && m_noticeRect.contains(pos)) {
        // A click on the notice closes it (like the close button of a KMessageWidget).
        hideNotice();
        emit noticeClosed();
        return;
    }
    m_pressPos = pos;
    m_lastPos = pos;
    m_dragStarted = false;
    m_internalDrag = false;
    m_press = Press::None;
    if (event->button() == Qt::MiddleButton) {
        m_press = Press::Pan;
        applyCursor(QStringLiteral("grabbing"));
        return;
    }
    if (event->button() == Qt::RightButton) {
        const auto sp = sheetPointAt(pos);
        if (sp) {
            const QJsonObject ctx = pointerEvent("context", *sp, event->modifiers());
            const QPoint global = event->globalPosition().toPoint();
            if (!ctx.isEmpty()) {
                emit contextMenuRequested(ctx, sp->page, global);
            } else if (overview() || m_sheetRect.contains(pos)) {
                // Empty paper: the sheet menu, in both views.
                emit contextMenuRequested(QJsonObject(), sp->page, global);
            }
        }
        return;
    }
    if (event->button() != Qt::LeftButton) {
        return;
    }
    if (isOnAddCard(pos)) {
        m_press = Press::AddCard;
        return;
    }
    m_pressSheet = sheetPointAt(pos);
    m_press = m_pressSheet ? Press::Sheet : Press::None;
}

void CanvasWindow::mouseMoveEvent(QMouseEvent* event) {
    const QPointF pos = event->position();
    const QPointF delta = pos - m_lastPos;
    m_lastPos = pos;
    if (m_press == Press::Pan) {
        if (overview()) {
            m_overviewScroll = std::max(0.0, m_overviewScroll - delta.y());
        } else {
            m_pan += delta;
        }
        updateLayout();
        update();
        return;
    }
    if (m_press == Press::Sheet && m_pressSheet) {
        if (!m_dragStarted &&
            (pos - m_pressPos).manhattanLength() >= QGuiApplication::styleHints()->startDragDistance()) {
            m_dragStarted = true;
            const QJsonObject r = pointerEvent("drag_start", *m_pressSheet, event->modifiers());
            const QString mode = r.value(QStringLiteral("mode")).toString();
            if (mode == QStringLiteral("internal")) {
                m_internalDrag = true;
                applyCursor(r.value(QStringLiteral("cursor")).toString());
            } else if (mode == QStringLiteral("dnd")) {
                m_press = Press::None;
                emit dragRequested(r.value(QStringLiteral("payload")).toObject());
                return;
            }
        }
        if (m_internalDrag) {
            if (const auto sp = sheetPointAt(pos); sp) {
                SheetPoint p = *sp;
                p.page = m_pressSheet->page;
                if (overview()) {
                    // Keep the coordinates relative to the sheet where the drag started.
                    for (const Card& c : std::as_const(m_cards)) {
                        if (c.page == p.page) {
                            p.xMm = (pos.x() - c.sheet.left()) / c.scale;
                            p.yMm = (pos.y() - c.sheet.top()) / c.scale;
                        }
                    }
                }
                pointerEvent("drag_move", p, event->modifiers());
            }
        }
        return;
    }
    if (event->buttons() == Qt::NoButton) {
        const auto sp = sheetPointAt(pos);
        if (sp) {
            applyCursor(pointerEvent("hover", *sp, event->modifiers())
                            .value(QStringLiteral("cursor"))
                            .toString());
        } else {
            applyCursor(QString());
        }
        if (m_state.value(QStringLiteral("slot_selected")).toBool()) {
            update(); // hover state of the handles
        }
    }
}

void CanvasWindow::mouseReleaseEvent(QMouseEvent* event) {
    const Press press = m_press;
    m_press = Press::None;
    if (press == Press::Pan) {
        applyCursor(QString());
        return;
    }
    if (press == Press::AddCard && event->button() == Qt::LeftButton && isOnAddCard(event->position())) {
        m_bridge->exec(QJsonObject{{QStringLiteral("AddPage"),
                                    QJsonObject{{QStringLiteral("initial_image_id"), QJsonValue()}}}});
        return;
    }
    if (press != Press::Sheet || !m_pressSheet) {
        // A click next to the sheet deselects.
        if (event->button() == Qt::LeftButton && !overview()) {
            m_bridge->action(QJsonValue(QStringLiteral("ClearSelection")));
        }
        return;
    }
    if (m_internalDrag) {
        pointerEvent("drag_end", *m_pressSheet, event->modifiers());
        m_internalDrag = false;
        applyCursor(QString());
        return;
    }
    if (!m_dragStarted) {
        pointerEvent("click", *m_pressSheet, event->modifiers());
    }
}

void CanvasWindow::mouseDoubleClickEvent(QMouseEvent* event) {
    if (event->button() != Qt::LeftButton) {
        return;
    }
    const auto sp = sheetPointAt(event->position());
    if (!sp) {
        return;
    }
    const QJsonObject r = pointerEvent("double_click", *sp, event->modifiers());
    const QJsonValue crop = r.value(QStringLiteral("open_crop"));
    if (crop.isDouble()) {
        emit cropRequested(static_cast<quint64>(crop.toDouble()));
        return;
    }
    if (overview()) {
        m_bridge->exec(QJsonObject{{QStringLiteral("SelectPage"),
                                    QJsonObject{{QStringLiteral("page_index"), sp->page}}}});
        m_bridge->exec(QJsonObject{{QStringLiteral("SetCanvasViewMode"), QStringLiteral("SinglePage")}});
    }
}

void CanvasWindow::wheelEvent(QWheelEvent* event) {
    const QPointF pos = event->position();
    const Qt::KeyboardModifiers mods = event->modifiers();
    const QPoint angle = event->angleDelta();
    const QPoint pixels = event->pixelDelta();
    const double steps = angle.y() / 120.0;
    if (mods & Qt::ControlModifier) {
        if (std::abs(steps) < 0.01) {
            return;
        }
        const double factor = std::pow(kWheelStep, steps);
        if (overview()) {
            m_overviewZoom = std::clamp(m_overviewZoom * factor, 0.4, 2.5);
            updateLayout();
            update();
        } else {
            setRealFactorAt(realFactor() * factor, pos);
        }
        event->accept();
        return;
    }
    if (mods & Qt::ShiftModifier) {
        // Shift + wheel zooms the image inside the frame under the pointer, one zoom step per
        // wheel notch (120). Touchpads and hi-res wheels send many small deltas: they are
        // collected until they add up to a notch.
        const double d = angle.y() != 0 ? angle.y() : angle.x();
        if (event->phase() == Qt::ScrollBegin || (m_frameWheel > 0) != (d > 0)) {
            m_frameWheel = 0.0;
        }
        m_frameWheel += d;
        if (const auto sp = sheetPointAt(pos); sp) {
            while (std::abs(m_frameWheel) >= 120.0) {
                const double step = m_frameWheel > 0 ? 1.0 : -1.0;
                m_frameWheel -= step * 120.0;
                pointerEvent("wheel", *sp, mods, step);
            }
        } else {
            m_frameWheel = 0.0;
        }
        event->accept();
        return;
    }
    const QPointF scroll = !pixels.isNull() ? QPointF(pixels) : QPointF(angle) / 120.0 * 40.0;
    if (overview()) {
        const double maxScroll = std::max(0.0, m_overviewContentHeight - height());
        m_overviewScroll = std::clamp(m_overviewScroll - scroll.y(), 0.0, maxScroll);
    } else {
        m_pan += scroll;
    }
    updateLayout();
    update();
    event->accept();
}

void CanvasWindow::keyPressEvent(QKeyEvent* event) {
    if (event->key() == Qt::Key_Shift) {
        update();
    }
    emit keyForwarded(event);
}

void CanvasWindow::keyReleaseEvent(QKeyEvent* event) {
    if (event->key() == Qt::Key_Shift) {
        update();
    }
    QOpenGLWindow::keyReleaseEvent(event);
}

} // namespace lumaprint
