#include "TemplateStudioDialog.h"

#include "Widgets.h"

#include <QApplication>
#include <QCheckBox>
#include <QComboBox>
#include <QDialogButtonBox>
#include <QFormLayout>
#include <QGridLayout>
#include <QHBoxLayout>
#include <QIcon>
#include <QJsonArray>
#include <QLabel>
#include <QLineEdit>
#include <QMouseEvent>
#include <QPainter>
#include <QPushButton>
#include <QRadioButton>
#include <QScrollArea>
#include <QSignalBlocker>
#include <QSpinBox>
#include <QSplitter>
#include <QStackedWidget>
#include <QVBoxLayout>

#include <QCursor>

#include <algorithm>
#include <array>
#include <cmath>
#include <optional>
#include <vector>

namespace lumaprint {

namespace {

// Same hit radii as lumaprint_shell::controller (HANDLE_HIT_RADIUS_PX, EDGE_HIT_BAND_PX).
constexpr double kHandleHitPx = 14.0;
constexpr double kEdgeHitPx = 7.0;
constexpr double kPad = 34.0;
constexpr double kMmPerInch = 25.4;

QRectF rectFromJson(const QJsonValue& v) {
    const QJsonObject o = v.toObject();
    return {o.value(QStringLiteral("x_mm")).toDouble(), o.value(QStringLiteral("y_mm")).toDouble(),
            o.value(QStringLiteral("width_mm")).toDouble(), o.value(QStringLiteral("height_mm")).toDouble()};
}

/// `[r0, c0, r1, c1]` of a JSON array, if it is one.
std::optional<std::array<int, 4>> spanFromJson(const QJsonValue& v) {
    const QJsonArray a = v.toArray();
    if (a.size() != 4) {
        return std::nullopt;
    }
    return std::array<int, 4>{a.at(0).toInt(), a.at(1).toInt(), a.at(2).toInt(), a.at(3).toInt()};
}

/// Geometry of the stage 1 grid, a port of TemplateStudioState::grid_cell_rect_mm,
/// grid_span_rect_mm and compute_bento_slots_mm (crates/shell/src/studio.rs).
struct StudioGrid {
    int rows = 2;
    int cols = 2;
    double top = 10, left = 10, bottom = 10, right = 10;
    double gapH = 5, gapV = 5;
    double paperW = 210, paperH = 297;
    std::vector<std::array<int, 4>> merged;
    std::vector<std::pair<int, int>> disabled;

    StudioGrid(const QJsonObject& s, const QRectF& paper) {
        rows = std::clamp(s.value(QStringLiteral("rows")).toInt(2), 1, 10);
        cols = std::clamp(s.value(QStringLiteral("cols")).toInt(2), 1, 10);
        const QJsonObject m = s.value(QStringLiteral("margins_mm")).toObject();
        top = m.value(QStringLiteral("top_mm")).toDouble();
        left = m.value(QStringLiteral("left_mm")).toDouble();
        bottom = m.value(QStringLiteral("bottom_mm")).toDouble();
        right = m.value(QStringLiteral("right_mm")).toDouble();
        gapH = s.value(QStringLiteral("gap_h_mm")).toDouble();
        gapV = s.value(QStringLiteral("gap_v_mm")).toDouble();
        paperW = paper.width();
        paperH = paper.height();
        for (const QJsonValue& v : s.value(QStringLiteral("merged_regions")).toArray()) {
            if (const auto span = spanFromJson(v)) {
                merged.push_back(*span);
            }
        }
        for (const QJsonValue& v : s.value(QStringLiteral("disabled_cells")).toArray()) {
            const QJsonArray a = v.toArray();
            if (a.size() == 2) {
                disabled.emplace_back(a.at(0).toInt(), a.at(1).toInt());
            }
        }
    }

    bool isDisabled(int r, int c) const {
        return std::find(disabled.begin(), disabled.end(), std::make_pair(r, c)) != disabled.end();
    }

    QRectF cell(int row, int col) const {
        const double availW = std::max(paperW - left - right, 20.0);
        const double availH = std::max(paperH - top - bottom, 20.0);
        const double cellW = std::max((availW - gapH * (cols - 1)) / cols, 4.0);
        const double cellH = std::max((availH - gapV * (rows - 1)) / rows, 4.0);
        return {left + col * (cellW + gapH), top + row * (cellH + gapV), cellW, cellH};
    }

    QRectF span(const std::array<int, 4>& s) const {
        const QRectF tl = cell(s[0], s[1]);
        const QRectF br = cell(s[2], s[3]);
        return {tl.x(), tl.y(), std::max(br.right() - tl.x(), 4.0), std::max(br.bottom() - tl.y(), 4.0)};
    }

    /// Active bento slots in reading order as (span, rectangle in mm).
    std::vector<std::pair<std::array<int, 4>, QRectF>> bentoSlots() const {
        std::vector<std::pair<std::array<int, 4>, QRectF>> out;
        std::vector<bool> visited(static_cast<size_t>(rows * cols), false);
        auto at = [&](int r, int c) { return static_cast<size_t>(r * cols + c); };
        for (int r = 0; r < rows; ++r) {
            for (int c = 0; c < cols; ++c) {
                if (visited[at(r, c)]) {
                    continue;
                }
                const auto it = std::find_if(merged.begin(), merged.end(), [&](const std::array<int, 4>& m) {
                    return r >= m[0] && r <= m[2] && c >= m[1] && c <= m[3];
                });
                if (it != merged.end()) {
                    const std::array<int, 4> s{(*it)[0], (*it)[1], std::min((*it)[2], rows - 1),
                                               std::min((*it)[3], cols - 1)};
                    for (int vr = std::max(s[0], 0); vr <= s[2]; ++vr) {
                        for (int vc = std::max(s[1], 0); vc <= s[3]; ++vc) {
                            visited[at(vr, vc)] = true;
                        }
                    }
                    if (!isDisabled(s[0], s[1])) {
                        out.emplace_back(s, span(s));
                    }
                } else {
                    visited[at(r, c)] = true;
                    if (!isDisabled(r, c)) {
                        out.emplace_back(std::array<int, 4>{r, c, r, c}, cell(r, c));
                    }
                }
            }
        }
        return out;
    }
};

/// Handle (or edge) of screen rectangle `r` under `pos` (port of the egui preview's
/// hit_test_resize / lumaprint_shell::drag::hit_test_handles_mm).
QString hitResize(const QRectF& r, const QPointF& pos) {
    struct Handle {
        QPointF at;
        const char* kind;
    };
    const Handle handles[] = {
        {r.topLeft(), "ResizeNW"},
        {r.topRight(), "ResizeNE"},
        {r.bottomLeft(), "ResizeSW"},
        {r.bottomRight(), "ResizeSE"},
        {{r.center().x(), r.top()}, "ResizeN"},
        {{r.center().x(), r.bottom()}, "ResizeS"},
        {{r.left(), r.center().y()}, "ResizeW"},
        {{r.right(), r.center().y()}, "ResizeE"},
    };
    double best = kHandleHitPx;
    const char* bestKind = nullptr;
    for (const Handle& h : handles) {
        const double d = std::hypot(pos.x() - h.at.x(), pos.y() - h.at.y());
        if (d <= best && (bestKind == nullptr || d < best)) {
            best = d;
            bestKind = h.kind;
        }
    }
    if (bestKind) {
        return QString::fromLatin1(bestKind);
    }
    if (!r.adjusted(-kEdgeHitPx, -kEdgeHitPx, kEdgeHitPx, kEdgeHitPx).contains(pos)) {
        return {};
    }
    const bool nl = std::abs(pos.x() - r.left()) <= kEdgeHitPx;
    const bool nr = std::abs(pos.x() - r.right()) <= kEdgeHitPx;
    const bool nt = std::abs(pos.y() - r.top()) <= kEdgeHitPx;
    const bool nb = std::abs(pos.y() - r.bottom()) <= kEdgeHitPx;
    if (nl && nt) return QStringLiteral("ResizeNW");
    if (nr && nt) return QStringLiteral("ResizeNE");
    if (nl && nb) return QStringLiteral("ResizeSW");
    if (nr && nb) return QStringLiteral("ResizeSE");
    if (nl) return QStringLiteral("ResizeW");
    if (nr) return QStringLiteral("ResizeE");
    if (nt) return QStringLiteral("ResizeN");
    if (nb) return QStringLiteral("ResizeS");
    return {};
}

void drawDashedRect(QPainter& p, const QRectF& r, const QColor& color, double dash, double gap) {
    QPen pen(color, 1.0);
    pen.setDashPattern({dash, gap});
    pen.setCosmetic(true);
    p.setPen(pen);
    p.setBrush(Qt::NoBrush);
    p.drawRect(r);
}

void drawCutMarks(QPainter& p, const QRectF& r, double scale) {
    const double gap = std::clamp(0.8 * scale, 2.0, 6.0);
    const double len = std::clamp(3.0 * scale, 5.0, 14.0);
    const double x0 = r.left(), y0 = r.top(), x1 = r.right(), y1 = r.bottom();
    p.setPen(QPen(QColor(55, 60, 68), 1.1));
    const QLineF lines[] = {
        {x0 - gap - len, y0, x0 - gap, y0}, {x0, y0 - gap - len, x0, y0 - gap},
        {x1 + gap, y0, x1 + gap + len, y0}, {x1, y0 - gap - len, x1, y0 - gap},
        {x0 - gap - len, y1, x0 - gap, y1}, {x0, y1 + gap, x0, y1 + gap + len},
        {x1 + gap, y1, x1 + gap + len, y1}, {x1, y1 + gap, x1, y1 + gap + len},
    };
    p.drawLines(lines, 8);
}

/// Sample caption below a slot for the caption mode (as in the egui preview).
QString sampleCaption(int index, const QRectF& slotMm, const QString& mode) {
    const QString nr = QStringLiteral("%1").arg(index + 1, 2, 10, QLatin1Char('0'));
    if (mode == QStringLiteral("Filename")) {
        return QStringLiteral("%1_%2.tif").arg(T("Photo"), nr);
    }
    if (mode == QStringLiteral("NumberAndFilename")) {
        return QStringLiteral("#%1  %2_%1.tif").arg(nr, T("Photo"));
    }
    if (mode == QStringLiteral("DimensionsAndPpi")) {
        return QStringLiteral("%1×%2 mm (360 ppi)").arg(fmtNum(slotMm.width(), 1), fmtNum(slotMm.height(), 1));
    }
    return {};
}

QCursor cursorForKind(const QString& kind, bool dragging) {
    if (kind == QStringLiteral("Move")) {
        return dragging ? Qt::ClosedHandCursor : Qt::OpenHandCursor;
    }
    if (kind == QStringLiteral("ResizeN") || kind == QStringLiteral("ResizeS")) {
        return Qt::SizeVerCursor;
    }
    if (kind == QStringLiteral("ResizeE") || kind == QStringLiteral("ResizeW")) {
        return Qt::SizeHorCursor;
    }
    if (kind == QStringLiteral("ResizeNW") || kind == QStringLiteral("ResizeSE")) {
        return Qt::SizeFDiagCursor;
    }
    if (kind == QStringLiteral("ResizeNE") || kind == QStringLiteral("ResizeSW")) {
        return Qt::SizeBDiagCursor;
    }
    return Qt::ArrowCursor;
}

QPushButton* smallButton(const QString& text, const char* icon, QWidget* parent) {
    auto* b = new QPushButton(text, parent);
    if (icon) {
        b->setIcon(QIcon::fromTheme(QString::fromLatin1(icon)));
    }
    b->setAutoDefault(false);
    return b;
}

/// Sets a length spin unless the user is typing in it.
void setSpin(LengthSpin* spin, double mm, const QString& unit) {
    spin->setUnit(unit);
    if (!spin->hasFocus()) {
        spin->setMm(mm);
    }
}

} // namespace

// ---------------------------------------------------------------------------------------------
// Preview

TemplateStudioPreview::TemplateStudioPreview(Bridge* bridge, QWidget* parent) : QWidget(parent), m_bridge(bridge) {
    setMouseTracking(true);
    setFocusPolicy(Qt::ClickFocus);
    setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Expanding);
}

QSize TemplateStudioPreview::sizeHint() const {
    return {680, 680};
}

QSize TemplateStudioPreview::minimumSizeHint() const {
    return {320, 320};
}

void TemplateStudioPreview::setModel(const QJsonObject& state, const QRectF& paperMm, const QRectF& printableMm,
                                     bool showRulers, const QString& unit) {
    m_state = state;
    m_paper = paperMm;
    m_printable = printableMm;
    m_showRulers = showRulers;
    m_unit = unit;
    updateCursor();
    update();
}

void TemplateStudioPreview::geometry(QRectF* sheet, double* scale) const {
    const double pw = std::max(m_paper.width(), 10.0);
    const double ph = std::max(m_paper.height(), 10.0);
    const double s = std::max(std::min((width() - 2.0 * kPad) / pw, (height() - 2.0 * kPad) / ph), 0.2);
    const QSizeF size(pw * s, ph * s);
    const QPointF center = QRectF(rect()).center() + QPointF(6.0, 6.0);
    *sheet = QRectF(center - QPointF(size.width() / 2.0, size.height() / 2.0), size);
    *scale = s;
}

QPointF TemplateStudioPreview::toMm(const QPointF& pos) const {
    QRectF sheet;
    double scale = 1.0;
    geometry(&sheet, &scale);
    return {(pos.x() - sheet.left()) / scale, (pos.y() - sheet.top()) / scale};
}

QRectF TemplateStudioPreview::mmToScreen(const QRectF& mm, const QRectF& sheet, double scale) const {
    return {sheet.left() + mm.x() * scale, sheet.top() + mm.y() * scale, mm.width() * scale, mm.height() * scale};
}

QString TemplateStudioPreview::freeHitKind(const QPointF& pos) const {
    QRectF sheet;
    double scale = 1.0;
    geometry(&sheet, &scale);
    const QJsonArray slotList = m_state.value(QStringLiteral("free_slots_mm")).toArray();
    const QJsonValue sel = m_state.value(QStringLiteral("selected_free_slot"));
    if (sel.isDouble()) {
        const int i = sel.toInt();
        if (i >= 0 && i < slotList.size()) {
            const QString kind = hitResize(mmToScreen(rectFromJson(slotList.at(i)), sheet, scale), pos);
            if (!kind.isEmpty()) {
                return kind;
            }
        }
    }
    for (qsizetype i = slotList.size() - 1; i >= 0; --i) {
        const QString kind = hitResize(mmToScreen(rectFromJson(slotList.at(i)), sheet, scale), pos);
        if (!kind.isEmpty()) {
            return kind;
        }
    }
    for (qsizetype i = slotList.size() - 1; i >= 0; --i) {
        if (mmToScreen(rectFromJson(slotList.at(i)), sheet, scale).contains(pos)) {
            return QStringLiteral("Move");
        }
    }
    return {};
}

void TemplateStudioPreview::updateCursor() {
    if (!m_state.value(QStringLiteral("is_free_mode")).toBool()) {
        setCursor(Qt::ArrowCursor);
        return;
    }
    const QJsonValue drag = m_state.value(QStringLiteral("active_free_drag"));
    if (drag.isObject()) {
        setCursor(cursorForKind(drag.toObject().value(QStringLiteral("kind")).toString(), true));
    } else if (m_hovering) {
        setCursor(cursorForKind(freeHitKind(m_hoverPos), false));
    } else {
        setCursor(Qt::ArrowCursor);
    }
}

void TemplateStudioPreview::mousePressEvent(QMouseEvent* event) {
    if (event->button() != Qt::LeftButton) {
        QWidget::mousePressEvent(event);
        return;
    }
    m_pressed = true;
    m_dragging = false;
    m_pressPos = event->position();
    m_pressShift = event->modifiers().testFlag(Qt::ShiftModifier);
    event->accept();
}

void TemplateStudioPreview::mouseMoveEvent(QMouseEvent* event) {
    m_hoverPos = event->position();
    m_hovering = true;
    if (m_pressed) {
        QRectF sheet;
        double scale = 1.0;
        geometry(&sheet, &scale);
        if (!m_dragging &&
            (event->position() - m_pressPos).manhattanLength() >= QApplication::startDragDistance()) {
            m_dragging = true;
            // The drag starts where the button went down, so a handle is never missed.
            const QPointF mm = toMm(m_pressPos);
            m_bridge->action("Studio", QJsonObject{{QStringLiteral("Press"),
                                                    QJsonObject{{QStringLiteral("x_mm"), mm.x()},
                                                                {QStringLiteral("y_mm"), mm.y()},
                                                                {QStringLiteral("shift"), m_pressShift},
                                                                {QStringLiteral("mm_per_px"), 1.0 / scale}}}});
        }
        if (m_dragging) {
            const QPointF mm = toMm(event->position());
            m_bridge->action("Studio", QJsonObject{{QStringLiteral("DragTo"),
                                                    QJsonObject{{QStringLiteral("x_mm"), mm.x()},
                                                                {QStringLiteral("y_mm"), mm.y()}}}});
        }
        event->accept();
        return;
    }
    updateCursor();
    if (m_state.value(QStringLiteral("is_free_mode")).toBool()) {
        update(); // hover highlight of the handles
    }
}

void TemplateStudioPreview::mouseReleaseEvent(QMouseEvent* event) {
    if (event->button() != Qt::LeftButton || !m_pressed) {
        QWidget::mouseReleaseEvent(event);
        return;
    }
    m_pressed = false;
    if (m_dragging) {
        m_dragging = false;
        m_bridge->action(QJsonValue(QJsonObject{{QStringLiteral("Studio"), QStringLiteral("Release")}}));
    } else {
        QRectF sheet;
        double scale = 1.0;
        geometry(&sheet, &scale);
        const QPointF mm = toMm(event->position());
        m_bridge->action("Studio",
                         QJsonObject{{QStringLiteral("Click"),
                                      QJsonObject{{QStringLiteral("x_mm"), mm.x()},
                                                  {QStringLiteral("y_mm"), mm.y()},
                                                  {QStringLiteral("shift"),
                                                   event->modifiers().testFlag(Qt::ShiftModifier)},
                                                  {QStringLiteral("mm_per_px"), 1.0 / scale}}}});
    }
    event->accept();
}

void TemplateStudioPreview::leaveEvent(QEvent* event) {
    m_hovering = false;
    update();
    QWidget::leaveEvent(event);
}

void TemplateStudioPreview::paintEvent(QPaintEvent*) {
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing);

    // Neutral studio backdrop (the sheet itself is a GUI drawing in sRGB).
    p.fillRect(rect(), QColor(30, 33, 38));

    QRectF sheet;
    double scale = 1.0;
    geometry(&sheet, &scale);

    // Shadow, paper, outline.
    p.fillRect(sheet.translated(4.0, 5.0), QColor(0, 0, 0, 110));
    p.fillRect(sheet, QColor(248, 248, 246));
    p.setPen(QPen(QColor(130, 135, 145), 1.0));
    p.setBrush(Qt::NoBrush);
    p.drawRect(sheet);

    if (m_showRulers) {
        paintRulers(p, sheet, scale);
    }

    drawDashedRect(p, mmToScreen(m_printable, sheet, scale), QColor(120, 150, 190, 120), 5.0, 4.0);

    if (m_state.value(QStringLiteral("is_free_mode")).toBool()) {
        paintStage2(p, sheet, scale);
    } else {
        paintStage1(p, sheet, scale);
    }
}

void TemplateStudioPreview::paintRulers(QPainter& p, const QRectF& sheet, double scale) const {
    const bool inch = m_unit == QStringLiteral("Inch");
    // Minor tick every 5 mm (1/4 inch), major tick with number every 50 mm (1 inch).
    const double minor = inch ? kMmPerInch / 4.0 : 5.0;
    const int majorEvery = inch ? 4 : 10;
    const QColor color(150, 156, 166);
    QFont f = font();
    f.setPointSizeF(std::max(6.0, f.pointSizeF() * 0.75));
    p.setFont(f);
    p.setPen(QPen(color, 1.0));
    const double rulerGap = 4.0;
    for (int i = 0; i * minor <= m_paper.width() + 1e-6; ++i) {
        const double x = sheet.left() + i * minor * scale;
        const bool major = i % majorEvery == 0;
        const double len = major ? 8.0 : 4.0;
        p.drawLine(QPointF(x, sheet.top() - rulerGap), QPointF(x, sheet.top() - rulerGap - len));
        if (major && i > 0) {
            const QString label = inch ? QString::number(i / majorEvery) : QString::number(i * 5);
            p.drawText(QRectF(x - 30.0, sheet.top() - rulerGap - 24.0, 60.0, 14.0), Qt::AlignCenter, label);
        }
    }
    for (int i = 0; i * minor <= m_paper.height() + 1e-6; ++i) {
        const double y = sheet.top() + i * minor * scale;
        const bool major = i % majorEvery == 0;
        const double len = major ? 8.0 : 4.0;
        p.drawLine(QPointF(sheet.left() - rulerGap, y), QPointF(sheet.left() - rulerGap - len, y));
        if (major && i > 0) {
            const QString label = inch ? QString::number(i / majorEvery) : QString::number(i * 5);
            p.drawText(QRectF(sheet.left() - rulerGap - 44.0, y - 7.0, 30.0, 14.0),
                       Qt::AlignRight | Qt::AlignVCenter, label);
        }
    }
}

void TemplateStudioPreview::paintSlotText(QPainter& p, const QRectF& r, int index, const QRectF& slotMm,
                                          bool free) const {
    QFont f = font();
    p.setFont(f);
    p.setPen(free ? QColor(20, 60, 110) : QColor(25, 65, 115));
    QString label;
    if (free) {
        label = QStringLiteral("#%1 (%2 × %3 mm)\nX=%4, Y=%5")
                    .arg(index + 1)
                    .arg(fmtNum(slotMm.width(), 1), fmtNum(slotMm.height(), 1), fmtNum(slotMm.x(), 1),
                         fmtNum(slotMm.y(), 1));
    } else {
        label = QStringLiteral("#%1 (%2 × %3 mm)")
                    .arg(index + 1)
                    .arg(fmtNum(slotMm.width(), 0), fmtNum(slotMm.height(), 0));
    }
    p.drawText(r, Qt::AlignCenter | Qt::TextWordWrap, label);

    const QString caption = sampleCaption(index, slotMm, m_state.value(QStringLiteral("caption_mode")).toString());
    if (!caption.isEmpty()) {
        QFont small = f;
        small.setPointSizeF(std::max(6.0, f.pointSizeF() * 0.85));
        p.setFont(small);
        p.setPen(QColor(55, 60, 70));
        p.drawText(QRectF(r.left(), r.bottom() - 12.0, r.width(), 16.0), Qt::AlignHCenter | Qt::AlignTop,
                   caption);
    }
}

void TemplateStudioPreview::paintStage1(QPainter& p, const QRectF& sheet, double scale) const {
    const StudioGrid grid(m_state, m_paper);
    for (int r = 0; r < grid.rows; ++r) {
        for (int c = 0; c < grid.cols; ++c) {
            const QRectF cell = mmToScreen(grid.cell(r, c), sheet, scale);
            drawDashedRect(p, cell, grid.isDisabled(r, c) ? QColor(205, 175, 175) : QColor(205, 210, 218), 4.0,
                           4.0);
        }
    }

    const bool cutMarks = m_state.value(QStringLiteral("cut_marks")).toBool();
    const auto slotList = grid.bentoSlots();
    for (size_t i = 0; i < slotList.size(); ++i) {
        const auto& [span, slotMm] = slotList[i];
        const QRectF r = mmToScreen(slotMm, sheet, scale);
        const bool merged = span[2] > span[0] || span[3] > span[1];
        p.setBrush(merged ? QColor(0, 130, 215, 42) : QColor(60, 130, 200, 26));
        p.setPen(QPen(QColor(45, 115, 190), 1.4));
        p.drawRoundedRect(r, 2.0, 2.0);
        if (cutMarks) {
            drawCutMarks(p, r, scale);
        }
        paintSlotText(p, r, static_cast<int>(i), slotMm, false);
    }

    if (const auto sel = spanFromJson(m_state.value(QStringLiteral("selected_cells")))) {
        const std::array<int, 4> s{std::clamp((*sel)[0], 0, grid.rows - 1), std::clamp((*sel)[1], 0, grid.cols - 1),
                                   std::clamp((*sel)[2], 0, grid.rows - 1), std::clamp((*sel)[3], 0, grid.cols - 1)};
        p.setBrush(Qt::NoBrush);
        p.setPen(QPen(palette().color(QPalette::Highlight), 2.4));
        p.drawRoundedRect(mmToScreen(grid.span(s), sheet, scale), 2.0, 2.0);
    }
}

void TemplateStudioPreview::paintStage2(QPainter& p, const QRectF& sheet, double scale) const {
    const QColor accent = palette().color(QPalette::Highlight);
    const QColor guide(0, 195, 255);

    const QJsonValue gx = m_state.value(QStringLiteral("snap_guide_x_mm"));
    if (gx.isDouble()) {
        const double x = sheet.left() + gx.toDouble() * scale;
        p.setPen(QPen(guide, 1.2));
        p.drawLine(QPointF(x, sheet.top()), QPointF(x, sheet.bottom()));
    }
    const QJsonValue gy = m_state.value(QStringLiteral("snap_guide_y_mm"));
    if (gy.isDouble()) {
        const double y = sheet.top() + gy.toDouble() * scale;
        p.setPen(QPen(guide, 1.2));
        p.drawLine(QPointF(sheet.left(), y), QPointF(sheet.right(), y));
    }

    const bool cutMarks = m_state.value(QStringLiteral("cut_marks")).toBool();
    const QJsonArray slotList = m_state.value(QStringLiteral("free_slots_mm")).toArray();
    const QJsonValue selValue = m_state.value(QStringLiteral("selected_free_slot"));
    const int sel = selValue.isDouble() ? selValue.toInt() : -1;
    for (qsizetype i = 0; i < slotList.size(); ++i) {
        const QRectF slotMm = rectFromJson(slotList.at(i));
        const QRectF r = mmToScreen(slotMm, sheet, scale);
        const bool isSel = i == sel;
        p.setBrush(isSel ? QColor(0, 135, 230, 48) : QColor(70, 130, 190, 26));
        p.setPen(QPen(isSel ? accent : QColor(55, 115, 180), isSel ? 2.0 : 1.3));
        p.drawRoundedRect(r, 2.0, 2.0);
        if (cutMarks) {
            drawCutMarks(p, r, scale);
        }
        paintSlotText(p, r, static_cast<int>(i), slotMm, true);

        if (isSel) {
            const QPointF handles[] = {
                r.topLeft(),
                r.topRight(),
                r.bottomLeft(),
                r.bottomRight(),
                {r.center().x(), r.top()},
                {r.center().x(), r.bottom()},
                {r.left(), r.center().y()},
                {r.right(), r.center().y()},
            };
            for (const QPointF& h : handles) {
                const bool hovered =
                    m_hovering && std::hypot(m_hoverPos.x() - h.x(), m_hoverPos.y() - h.y()) <= kHandleHitPx;
                const double sz = hovered ? 11.0 : 9.0;
                p.setBrush(hovered ? accent : QColor(Qt::white));
                p.setPen(QPen(hovered ? QColor(Qt::white) : accent, 1.8));
                p.drawRoundedRect(QRectF(h.x() - sz / 2.0, h.y() - sz / 2.0, sz, sz), 2.0, 2.0);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Dialog

TemplateStudioDialog::TemplateStudioDialog(Bridge* bridge, QWidget* parent) : QDialog(parent), m_bridge(bridge) {
    setWindowTitle(T("Template studio – bento wizard & free slot editor"));
    setSizeGripEnabled(true);
    setMinimumSize(840, 540);
    resize(1160, 780);

    const QJsonObject doc = m_bridge->queryObject("doc");
    m_paperKey = doc.value(QStringLiteral("printer")).toObject().value(QStringLiteral("paper_size_key")).toString();

    auto* root = new QVBoxLayout(this);

    // Header: name, orientation, stage badge.
    auto* header = new QHBoxLayout;
    auto* nameLabel = new QLabel(T("Template name:"), this);
    m_name = new QLineEdit(this);
    m_name->setMinimumWidth(220);
    m_name->setClearButtonEnabled(true);
    nameLabel->setBuddy(m_name);
    header->addWidget(nameLabel);
    header->addWidget(m_name);
    header->addSpacing(16);
    header->addWidget(new QLabel(T("Orientation:"), this));
    m_portrait = new QRadioButton(T("Portrait"), this);
    m_portrait->setIcon(QIcon::fromTheme(QStringLiteral("document-portrait")));
    m_landscape = new QRadioButton(T("Landscape"), this);
    m_landscape->setIcon(QIcon::fromTheme(QStringLiteral("document-landscape")));
    header->addWidget(m_portrait);
    header->addWidget(m_landscape);
    header->addStretch(1);
    m_stepBadge = new QLabel(this);
    QFont bold = m_stepBadge->font();
    bold.setBold(true);
    m_stepBadge->setFont(bold);
    header->addWidget(m_stepBadge);
    root->addLayout(header);

    // Body: controls left, preview right.
    auto* splitter = new QSplitter(Qt::Horizontal, this);
    auto* scroll = new QScrollArea(splitter);
    scroll->setWidgetResizable(true);
    scroll->setFrameShape(QFrame::NoFrame);
    scroll->setHorizontalScrollBarPolicy(Qt::ScrollBarAlwaysOff);
    auto* left = new QWidget(scroll);
    auto* leftLayout = new QVBoxLayout(left);
    leftLayout->setContentsMargins(0, 0, 6, 0);
    m_stages = new QStackedWidget(left);
    auto* stage1 = new QWidget(m_stages);
    auto* stage2 = new QWidget(m_stages);
    buildStage1(stage1);
    buildStage2(stage2);
    m_stages->addWidget(stage1);
    m_stages->addWidget(stage2);
    leftLayout->addWidget(m_stages);

    auto* commonSection = new Section(T("Cut marks & caption"), left);
    QWidget* common = commonSection->body();
    auto* commonForm = new QFormLayout(common);
    commonForm->setContentsMargins(0, 0, 0, 0);
    m_cutMarks = new QCheckBox(T("Corner cut marks around each slot"), common);
    commonForm->addRow(m_cutMarks);
    m_caption = new QComboBox(common);
    m_caption->addItem(T("None"), QStringLiteral("None"));
    m_caption->addItem(T("File name"), QStringLiteral("Filename"));
    m_caption->addItem(T("Slot no. + file name (#01 …)"), QStringLiteral("NumberAndFilename"));
    m_caption->addItem(T("Image size (mm) & resolution (ppi)"), QStringLiteral("DimensionsAndPpi"));
    commonForm->addRow(T("Caption:"), m_caption);
    leftLayout->addWidget(commonSection);
    leftLayout->addStretch(1);
    scroll->setWidget(left);
    scroll->setMinimumWidth(330);

    m_preview = new TemplateStudioPreview(m_bridge, splitter);
    splitter->addWidget(scroll);
    splitter->addWidget(m_preview);
    splitter->setStretchFactor(0, 0);
    splitter->setStretchFactor(1, 1);
    splitter->setCollapsible(0, false);
    splitter->setCollapsible(1, false);
    splitter->setSizes({380, 780});
    root->addWidget(splitter, 1);

    // Footer: paper and slot count, Save / Cancel.
    auto* footer = new QHBoxLayout;
    m_status = new QLabel(this);
    footer->addWidget(m_status, 1);
    auto* buttons = new QDialogButtonBox(QDialogButtonBox::Cancel, this);
    m_save = buttons->addButton(T("Save template & apply to sheet"), QDialogButtonBox::AcceptRole);
    m_save->setIcon(QIcon::fromTheme(QStringLiteral("document-save")));
    // No default button: Return in a spin box or the name field must not save and close.
    for (QAbstractButton* b : buttons->buttons()) {
        if (auto* pb = qobject_cast<QPushButton*>(b)) {
            pb->setAutoDefault(false);
            pb->setDefault(false);
        }
    }
    footer->addWidget(buttons);
    root->addLayout(footer);

    connect(buttons, &QDialogButtonBox::rejected, this, &QDialog::reject);
    connect(m_save, &QPushButton::clicked, this, [this] {
        m_bridge->action(QJsonValue(QJsonObject{{QStringLiteral("Studio"), QStringLiteral("Save")}}));
        accept();
    });

    connect(m_name, &QLineEdit::textEdited, this, [this](const QString& text) {
        QJsonObject s = m_state;
        s.insert(QStringLiteral("name"), text);
        sendState(s);
    });
    connect(m_portrait, &QRadioButton::toggled, this, [this](bool on) {
        if (on) {
            studioOp("SetOrientation", QStringLiteral("Portrait"));
        }
    });
    connect(m_landscape, &QRadioButton::toggled, this, [this](bool on) {
        if (on) {
            studioOp("SetOrientation", QStringLiteral("Landscape"));
        }
    });
    connect(m_cutMarks, &QCheckBox::toggled, this, [this](bool on) {
        QJsonObject s = m_state;
        s.insert(QStringLiteral("cut_marks"), on);
        sendState(s);
    });
    connect(m_caption, &QComboBox::currentIndexChanged, this, [this](int) {
        QJsonObject s = m_state;
        s.insert(QStringLiteral("caption_mode"), m_caption->currentData().toString());
        sendState(s);
    });

    connect(m_bridge, &Bridge::changed, this, &TemplateStudioDialog::refresh);
    refresh();
}

void TemplateStudioDialog::buildStage1(QWidget* page) {
    auto* layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 0, 0);

    // 1. Base grid & margins
    auto* gridBoxSection = new Section(T("1. Base grid & margins (mm)"), page, true);
    QWidget* gridBox = gridBoxSection->body();
    m_gridForm = new QFormLayout(gridBox);
    m_gridForm->setContentsMargins(0, 0, 0, 0);

    auto* rowsCols = new QWidget(gridBox);
    auto* rc = new QHBoxLayout(rowsCols);
    rc->setContentsMargins(0, 0, 0, 0);
    m_rows = new QSpinBox(rowsCols);
    m_cols = new QSpinBox(rowsCols);
    for (QSpinBox* s : {m_rows, m_cols}) {
        s->setRange(1, 10);
        s->setKeyboardTracking(false);
    }
    rc->addWidget(m_rows);
    rc->addWidget(new QLabel(QStringLiteral("×"), rowsCols));
    rc->addWidget(m_cols);
    rc->addStretch(1);
    m_gridForm->addRow(T("Rows × columns:"), rowsCols);

    m_linkMargins = new QCheckBox(T("Link all 4 sides"), gridBox);
    m_linkMargins->setIcon(QIcon::fromTheme(QStringLiteral("link")));
    m_gridForm->addRow(T("Outer margins:"), m_linkMargins);

    auto pairRow = [](QWidget* parent, LengthSpin* a, LengthSpin* b) {
        auto* w = new QWidget(parent);
        auto* h = new QHBoxLayout(w);
        h->setContentsMargins(0, 0, 0, 0);
        h->addWidget(a, 1);
        if (b) {
            h->addWidget(new QLabel(QStringLiteral("×"), w));
            h->addWidget(b, 1);
        }
        return w;
    };
    auto makeSpin = [](QWidget* parent, double maxMm) {
        auto* s = new LengthSpin(parent);
        s->setRangeMm(0.0, maxMm);
        return s;
    };

    m_marginAll = makeSpin(gridBox, 80.0);
    m_marginAllRow = pairRow(gridBox, m_marginAll, nullptr);
    m_gridForm->addRow(T("Margin all round:"), m_marginAllRow);

    m_marginTop = makeSpin(gridBox, 80.0);
    m_marginBottom = makeSpin(gridBox, 80.0);
    m_marginTbRow = pairRow(gridBox, m_marginTop, m_marginBottom);
    m_gridForm->addRow(T("Top / bottom:"), m_marginTbRow);

    m_marginLeft = makeSpin(gridBox, 80.0);
    m_marginRight = makeSpin(gridBox, 80.0);
    m_marginLrRow = pairRow(gridBox, m_marginLeft, m_marginRight);
    m_gridForm->addRow(T("Left / right:"), m_marginLrRow);

    m_gapH = makeSpin(gridBox, 50.0);
    m_gapV = makeSpin(gridBox, 50.0);
    m_gridForm->addRow(T("Gutter H / V:"), pairRow(gridBox, m_gapH, m_gapV));
    layout->addWidget(gridBoxSection);

    auto setInt = [this](const char* key, int v) {
        QJsonObject s = m_state;
        s.insert(QString::fromLatin1(key), v);
        sendState(s);
    };
    connect(m_rows, &QSpinBox::valueChanged, this, [setInt](int v) { setInt("rows", v); });
    connect(m_cols, &QSpinBox::valueChanged, this, [setInt](int v) { setInt("cols", v); });
    connect(m_linkMargins, &QCheckBox::toggled, this, [this](bool on) {
        QJsonObject s = m_state;
        s.insert(QStringLiteral("uniform_margins"), on);
        sendState(s);
    });
    auto setMargin = [this](std::initializer_list<const char*> keys, double mm) {
        QJsonObject s = m_state;
        QJsonObject m = s.value(QStringLiteral("margins_mm")).toObject();
        for (const char* k : keys) {
            m.insert(QString::fromLatin1(k), mm);
        }
        s.insert(QStringLiteral("margins_mm"), m);
        sendState(s);
    };
    connect(m_marginAll, &LengthSpin::mmEdited, this,
            [setMargin](double mm) { setMargin({"top_mm", "left_mm", "bottom_mm", "right_mm"}, mm); });
    connect(m_marginTop, &LengthSpin::mmEdited, this, [setMargin](double mm) { setMargin({"top_mm"}, mm); });
    connect(m_marginBottom, &LengthSpin::mmEdited, this, [setMargin](double mm) { setMargin({"bottom_mm"}, mm); });
    connect(m_marginLeft, &LengthSpin::mmEdited, this, [setMargin](double mm) { setMargin({"left_mm"}, mm); });
    connect(m_marginRight, &LengthSpin::mmEdited, this, [setMargin](double mm) { setMargin({"right_mm"}, mm); });
    auto setDouble = [this](const char* key, double v) {
        QJsonObject s = m_state;
        s.insert(QString::fromLatin1(key), v);
        sendState(s);
    };
    connect(m_gapH, &LengthSpin::mmEdited, this, [setDouble](double mm) { setDouble("gap_h_mm", mm); });
    connect(m_gapV, &LengthSpin::mmEdited, this, [setDouble](double mm) { setDouble("gap_v_mm", mm); });

    // 2. Merge cells
    auto* mergeBoxSection = new Section(T("2. Merge cells (bento layout)"), page);
    QWidget* mergeBox = mergeBoxSection->body();
    auto* mergeLayout = new QVBoxLayout(mergeBox);
    mergeLayout->setContentsMargins(0, 0, 0, 0);
    auto* hint = new QLabel(T("Click cells in the sheet on the right, or drag across several cells:"), mergeBox);
    hint->setWordWrap(true);
    mergeLayout->addWidget(hint);
    auto* cellButtons = new QHBoxLayout;
    m_merge = smallButton(T("Merge cells"), "merge", mergeBox);
    m_split = smallButton(T("Split"), "split", mergeBox);
    m_toggleEmpty = smallButton(T("Cell empty / active"), "edit-clear", mergeBox);
    cellButtons->addWidget(m_merge);
    cellButtons->addWidget(m_split);
    cellButtons->addWidget(m_toggleEmpty);
    cellButtons->addStretch(1);
    mergeLayout->addLayout(cellButtons);
    connect(m_merge, &QPushButton::clicked, this, [this] { studioOp("Merge"); });
    connect(m_split, &QPushButton::clicked, this, [this] { studioOp("Unmerge"); });
    connect(m_toggleEmpty, &QPushButton::clicked, this, [this] { studioOp("ToggleDisabled"); });

    mergeLayout->addWidget(new QLabel(T("Quick templates:"), mergeBox));
    auto* quick = new QGridLayout;
    const QString quickLabels[] = {T("Standard grid"), T("1 large top + 3 below"), T("1 large left + 2 right"),
                                   T("Panorama + 2 below")};
    for (int i = 0; i < 4; ++i) {
        auto* b = smallButton(quickLabels[i], nullptr, mergeBox);
        quick->addWidget(b, i / 2, i % 2);
        connect(b, &QPushButton::clicked, this, [this, i] { studioOp("QuickTemplate", i); });
    }
    mergeLayout->addLayout(quick);
    layout->addWidget(mergeBoxSection);

    // 3. One-way switch to the free slot editor
    auto* freeBoxSection = new Section(T("3. Free slot editor (one-way)"), page);
    QWidget* freeBox = freeBoxSection->body();
    auto* freeLayout = new QVBoxLayout(freeBox);
    freeLayout->setContentsMargins(0, 0, 0, 0);
    auto* freeHint = new QLabel(
        T("For free mouse placement & exact millimeter sizes. You cannot go back to the grid afterwards."), freeBox);
    freeHint->setWordWrap(true);
    freeLayout->addWidget(freeHint);
    auto* enterFree = smallButton(T("Switch to free mode (no way back)"), "object-unlocked", freeBox);
    freeLayout->addWidget(enterFree, 0, Qt::AlignLeft);
    connect(enterFree, &QPushButton::clicked, this, [this] { studioOp("EnterFreeMode"); });
    layout->addWidget(freeBoxSection);
}

void TemplateStudioDialog::buildStage2(QWidget* page) {
    auto* layout = new QVBoxLayout(page);
    layout->setContentsMargins(0, 0, 0, 0);

    // 1. Stamps & snapping
    auto* addBoxSection = new Section(T("1. Add slots & snapping"), page, true);
    QWidget* addBox = addBoxSection->body();
    auto* addLayout = new QVBoxLayout(addBox);
    addLayout->setContentsMargins(0, 0, 0, 0);
    m_snap = new QCheckBox(T("Magnetic snapping (edges, center & slots)"), addBox);
    m_snap->setIcon(QIcon::fromTheme(QStringLiteral("snap-nodes-cusp")));
    addLayout->addWidget(m_snap);
    connect(m_snap, &QCheckBox::toggled, this, [this](bool on) {
        QJsonObject s = m_state;
        s.insert(QStringLiteral("snap_enabled"), on);
        sendState(s);
    });
    addLayout->addWidget(new QLabel(T("Fixed-size stamps:"), addBox));
    struct Stamp {
        QString label;
        double w;
        double h;
    };
    const Stamp stamps[] = {
        {T("+ Free slot"), 80.0, 80.0},
        {QStringLiteral("+ 9×13 cm"), 89.0, 127.0},
        {QStringLiteral("+ 10×15 cm"), 102.0, 152.0},
        {QStringLiteral("+ 13×18 cm"), 127.0, 178.0},
        {QStringLiteral("+ 15×20 cm"), 152.0, 203.0},
        {QStringLiteral("+ 20×30 cm"), 203.0, 305.0},
    };
    auto* stampGrid = new QGridLayout;
    int i = 0;
    for (const Stamp& st : stamps) {
        auto* b = smallButton(st.label, nullptr, addBox);
        stampGrid->addWidget(b, i / 3, i % 3);
        const double w = st.w;
        const double h = st.h;
        connect(b, &QPushButton::clicked, this, [this, w, h] {
            studioOp("AddStamp", QJsonObject{{QStringLiteral("width_mm"), w}, {QStringLiteral("height_mm"), h}});
        });
        ++i;
    }
    addLayout->addLayout(stampGrid);
    layout->addWidget(addBoxSection);

    // 2. Inspector of the selected slot
    m_inspector = new Section(QString(), page);
    auto* inspectorLayout = new QVBoxLayout(m_inspector->body());
    inspectorLayout->setContentsMargins(0, 0, 0, 0);
    m_inspectorStack = new QStackedWidget(m_inspector);
    auto* empty = new QLabel(T("Click a slot in the sheet on the right to edit its exact millimeter size."),
                             m_inspectorStack);
    empty->setWordWrap(true);
    empty->setAlignment(Qt::AlignTop | Qt::AlignLeft);
    auto* editor = new QWidget(m_inspectorStack);
    auto* edLayout = new QVBoxLayout(editor);
    edLayout->setContentsMargins(0, 0, 0, 0);
    auto* form = new QFormLayout;
    auto pair = [editor](LengthSpin* a, LengthSpin* b) {
        auto* w = new QWidget(editor);
        auto* h = new QHBoxLayout(w);
        h->setContentsMargins(0, 0, 0, 0);
        h->addWidget(a, 1);
        h->addWidget(b, 1);
        return w;
    };
    m_slotX = new LengthSpin(editor);
    m_slotY = new LengthSpin(editor);
    m_slotW = new LengthSpin(editor);
    m_slotH = new LengthSpin(editor);
    form->addRow(T("Position X / Y:"), pair(m_slotX, m_slotY));
    form->addRow(T("Width / height:"), pair(m_slotW, m_slotH));
    edLayout->addLayout(form);

    auto setField = [this](const char* key, double mm) {
        editSelectedSlot([key, mm](QJsonObject& r) { r.insert(QString::fromLatin1(key), mm); });
    };
    connect(m_slotX, &LengthSpin::mmEdited, this, [setField](double mm) { setField("x_mm", mm); });
    connect(m_slotY, &LengthSpin::mmEdited, this, [setField](double mm) { setField("y_mm", mm); });
    connect(m_slotW, &LengthSpin::mmEdited, this, [setField](double mm) { setField("width_mm", mm); });
    connect(m_slotH, &LengthSpin::mmEdited, this, [setField](double mm) { setField("height_mm", mm); });

    auto* actions = new QGridLayout;
    auto* swap = smallButton(T("Swap width and height"), "transform-rotate", editor);
    auto* centerH = smallButton(T("Center horizontally"), "align-horizontal-center", editor);
    auto* centerV = smallButton(T("Center vertically"), "align-vertical-center", editor);
    auto* duplicate = smallButton(T("Duplicate"), "edit-copy", editor);
    m_deleteSlot = smallButton(T("Delete"), "edit-delete", editor);
    actions->addWidget(swap, 0, 0, 1, 2);
    actions->addWidget(centerH, 1, 0);
    actions->addWidget(centerV, 1, 1);
    actions->addWidget(duplicate, 2, 0);
    actions->addWidget(m_deleteSlot, 2, 1);
    edLayout->addLayout(actions);

    connect(swap, &QPushButton::clicked, this, [this] {
        editSelectedSlot([](QJsonObject& r) {
            const QJsonValue w = r.value(QStringLiteral("width_mm"));
            r.insert(QStringLiteral("width_mm"), r.value(QStringLiteral("height_mm")));
            r.insert(QStringLiteral("height_mm"), w);
        });
    });
    connect(centerH, &QPushButton::clicked, this, [this] {
        const double pw = m_paper.width();
        editSelectedSlot([pw](QJsonObject& r) {
            r.insert(QStringLiteral("x_mm"), std::max((pw - r.value(QStringLiteral("width_mm")).toDouble()) * 0.5, 0.0));
        });
    });
    connect(centerV, &QPushButton::clicked, this, [this] {
        const double ph = m_paper.height();
        editSelectedSlot([ph](QJsonObject& r) {
            r.insert(QStringLiteral("y_mm"),
                     std::max((ph - r.value(QStringLiteral("height_mm")).toDouble()) * 0.5, 0.0));
        });
    });
    connect(duplicate, &QPushButton::clicked, this, [this] { studioOp("DuplicateSelected"); });
    connect(m_deleteSlot, &QPushButton::clicked, this, [this] { studioOp("DeleteSelected"); });

    m_inspectorStack->addWidget(empty);
    m_inspectorStack->addWidget(editor);
    inspectorLayout->addWidget(m_inspectorStack);
    layout->addWidget(m_inspector);
}

void TemplateStudioDialog::sendState(const QJsonObject& state) {
    m_bridge->action("Studio", QJsonObject{{QStringLiteral("SetState"), state}});
}

void TemplateStudioDialog::studioOp(const char* op) {
    m_bridge->action(QJsonValue(QJsonObject{{QStringLiteral("Studio"), QString::fromLatin1(op)}}));
}

void TemplateStudioDialog::studioOp(const char* op, const QJsonValue& payload) {
    m_bridge->action("Studio", QJsonObject{{QString::fromLatin1(op), payload}});
}

void TemplateStudioDialog::editSelectedSlot(const std::function<void(QJsonObject&)>& edit) {
    const QJsonValue sel = m_state.value(QStringLiteral("selected_free_slot"));
    QJsonArray slotList = m_state.value(QStringLiteral("free_slots_mm")).toArray();
    if (!sel.isDouble()) {
        return;
    }
    const int i = sel.toInt();
    if (i < 0 || i >= slotList.size()) {
        return;
    }
    QJsonObject r = slotList.at(i).toObject();
    edit(r);
    slotList.replace(i, r);
    QJsonObject s = m_state;
    s.insert(QStringLiteral("free_slots_mm"), slotList);
    sendState(s);
}

int TemplateStudioDialog::slotCount() const {
    if (m_state.value(QStringLiteral("is_free_mode")).toBool()) {
        return static_cast<int>(m_state.value(QStringLiteral("free_slots_mm")).toArray().size());
    }
    return static_cast<int>(StudioGrid(m_state, m_paper).bentoSlots().size());
}

void TemplateStudioDialog::refresh() {
    m_state = m_bridge->queryObject("studio");
    const QJsonObject paper = m_bridge->queryObject("studio_paper");
    const QJsonObject pm = paper.value(QStringLiteral("paper")).toObject();
    m_paper = QRectF(0.0, 0.0, pm.value(QStringLiteral("width_mm")).toDouble(210.0),
                     pm.value(QStringLiteral("height_mm")).toDouble(297.0));
    m_printable = rectFromJson(paper.value(QStringLiteral("printable")));
    const QJsonObject appState = m_bridge->queryObject("state");
    const QString unit = appState.value(QStringLiteral("display_unit")).toString(QStringLiteral("Mm"));

    const bool free = m_state.value(QStringLiteral("is_free_mode")).toBool();
    const int count = slotCount();

    // Header
    const QString name = m_state.value(QStringLiteral("name")).toString();
    if (m_name->text() != name) {
        const QSignalBlocker b(m_name);
        m_name->setText(name);
    }
    const bool landscape = m_state.value(QStringLiteral("orientation")).toString() == QStringLiteral("Landscape");
    {
        const QSignalBlocker b1(m_portrait);
        const QSignalBlocker b2(m_landscape);
        m_portrait->setChecked(!landscape);
        m_landscape->setChecked(landscape);
    }
    m_stepBadge->setText(free ? T("Step 2: free slot editor (one-way)") : T("Step 1: grid & bento wizard"));
    m_stages->setCurrentIndex(free ? 1 : 0);

    if (!free) {
        {
            const QSignalBlocker b1(m_rows);
            const QSignalBlocker b2(m_cols);
            if (!m_rows->hasFocus()) {
                m_rows->setValue(m_state.value(QStringLiteral("rows")).toInt(2));
            }
            if (!m_cols->hasFocus()) {
                m_cols->setValue(m_state.value(QStringLiteral("cols")).toInt(2));
            }
        }
        const bool uniform = m_state.value(QStringLiteral("uniform_margins")).toBool();
        {
            const QSignalBlocker b(m_linkMargins);
            m_linkMargins->setChecked(uniform);
        }
        m_gridForm->setRowVisible(m_marginAllRow, uniform);
        m_gridForm->setRowVisible(m_marginTbRow, !uniform);
        m_gridForm->setRowVisible(m_marginLrRow, !uniform);
        const QJsonObject m = m_state.value(QStringLiteral("margins_mm")).toObject();
        setSpin(m_marginAll, m.value(QStringLiteral("top_mm")).toDouble(), unit);
        setSpin(m_marginTop, m.value(QStringLiteral("top_mm")).toDouble(), unit);
        setSpin(m_marginBottom, m.value(QStringLiteral("bottom_mm")).toDouble(), unit);
        setSpin(m_marginLeft, m.value(QStringLiteral("left_mm")).toDouble(), unit);
        setSpin(m_marginRight, m.value(QStringLiteral("right_mm")).toDouble(), unit);
        setSpin(m_gapH, m_state.value(QStringLiteral("gap_h_mm")).toDouble(), unit);
        setSpin(m_gapV, m_state.value(QStringLiteral("gap_v_mm")).toDouble(), unit);

        const auto sel = spanFromJson(m_state.value(QStringLiteral("selected_cells")));
        m_merge->setEnabled(sel && ((*sel)[2] > (*sel)[0] || (*sel)[3] > (*sel)[1]));
        m_split->setEnabled(sel.has_value());
        m_toggleEmpty->setEnabled(sel.has_value());
    } else {
        {
            const QSignalBlocker b(m_snap);
            m_snap->setChecked(m_state.value(QStringLiteral("snap_enabled")).toBool());
        }
        const QJsonArray slotList = m_state.value(QStringLiteral("free_slots_mm")).toArray();
        const QJsonValue selValue = m_state.value(QStringLiteral("selected_free_slot"));
        const int sel = selValue.isDouble() ? selValue.toInt() : -1;
        if (sel >= 0 && sel < slotList.size()) {
            m_inspector->setTitle(Tf("2. Slot #{slot} (manual size)", {{"slot", QString::number(sel + 1)}}));
            m_inspectorStack->setCurrentIndex(1);
            const QRectF r = rectFromJson(slotList.at(sel));
            const double maxW = std::max(m_paper.width(), 20.0);
            const double maxH = std::max(m_paper.height(), 20.0);
            m_slotX->setRangeMm(0.0, maxW - 10.0);
            m_slotY->setRangeMm(0.0, maxH - 10.0);
            m_slotW->setRangeMm(10.0, maxW);
            m_slotH->setRangeMm(10.0, maxH);
            setSpin(m_slotX, r.x(), unit);
            setSpin(m_slotY, r.y(), unit);
            setSpin(m_slotW, r.width(), unit);
            setSpin(m_slotH, r.height(), unit);
            m_deleteSlot->setEnabled(slotList.size() > 1);
        } else {
            m_inspector->setTitle(QString());
            m_inspectorStack->setCurrentIndex(0);
        }
    }

    // Common
    {
        const QSignalBlocker b(m_cutMarks);
        m_cutMarks->setChecked(m_state.value(QStringLiteral("cut_marks")).toBool());
    }
    {
        const QSignalBlocker b(m_caption);
        const int idx = m_caption->findData(m_state.value(QStringLiteral("caption_mode")).toString());
        m_caption->setCurrentIndex(std::max(idx, 0));
    }

    m_status->setText(Tf("Paper size: {paper} ({width} × {height} mm)  ·  {count} active slots",
                         {{"paper", m_paperKey},
                          {"width", fmtNum(m_paper.width(), 1)},
                          {"height", fmtNum(m_paper.height(), 1)},
                          {"count", QString::number(count)}}));
    m_save->setEnabled(!name.trimmed().isEmpty() && count > 0);

    m_preview->setModel(m_state, m_paper, m_printable, appState.value(QStringLiteral("show_rulers")).toBool(), unit);
}

} // namespace lumaprint
