#include "CropDialog.h"

#include "Widgets.h"

#include <KMessageWidget>

#include <QDialogButtonBox>
#include <QDoubleSpinBox>
#include <QFormLayout>
#include <QHBoxLayout>
#include <QIcon>
#include <QLabel>
#include <QMouseEvent>
#include <QPainter>
#include <QPushButton>
#include <QSignalBlocker>
#include <QSlider>
#include <QVBoxLayout>

#include <cmath>
#include <functional>

namespace lumaprint {

namespace {

enum Edge : int { Left = 1, Top = 2, Right = 4, Bottom = 8 };

/// Mouse distance (px) within which an edge of the crop frame can be grabbed.
constexpr double kGrab = 8.0;

} // namespace

/// The source image with the crop frame on top (outside darkened). The frame's edges and
/// corners can be dragged; the preview reports the new edges in percent through callbacks.
class CropPreview : public QWidget {
public:
    explicit CropPreview(QWidget* parent = nullptr) : QWidget(parent) {
        setMouseTracking(true);
        setMinimumSize(320, 240);
        setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Expanding);
    }

    std::function<void()> dragStarted;
    std::function<void(const std::array<double, 4>&)> edgesChanged;
    std::function<void()> dragFinished;

    void setImage(const QImage& image) {
        m_image = image;
        updateGeometry();
        update();
    }
    void setEdges(const std::array<double, 4>& edges) {
        m_edges = edges;
        update();
    }
    void setLimits(double max, double step) {
        m_max = max;
        m_step = step;
    }

    QSize sizeHint() const override {
        if (m_image.isNull()) {
            return {640, 480};
        }
        return m_image.size().scaled(QSize(720, 540), Qt::KeepAspectRatio) + QSize(16, 16);
    }

protected:
    void paintEvent(QPaintEvent*) override {
        QPainter p(this);
        p.setRenderHint(QPainter::Antialiasing);
        p.setRenderHint(QPainter::SmoothPixmapTransform);
        const QRectF img = imageRect();
        if (img.isEmpty()) {
            return;
        }
        p.drawImage(img, m_image);

        const QRectF crop = cropRect(img);
        // Darken what is cut away.
        const QColor shade(0, 0, 0, 150);
        p.fillRect(QRectF(img.left(), img.top(), img.width(), crop.top() - img.top()), shade);
        p.fillRect(QRectF(img.left(), crop.bottom(), img.width(), img.bottom() - crop.bottom()), shade);
        p.fillRect(QRectF(img.left(), crop.top(), crop.left() - img.left(), crop.height()), shade);
        p.fillRect(QRectF(crop.right(), crop.top(), img.right() - crop.right(), crop.height()), shade);

        // Rule-of-thirds guides inside the frame.
        p.setPen(QPen(QColor(255, 255, 255, 70), 1.0));
        for (int i = 1; i < 3; ++i) {
            const double x = crop.left() + crop.width() * i / 3.0;
            const double y = crop.top() + crop.height() * i / 3.0;
            p.drawLine(QPointF(x, crop.top()), QPointF(x, crop.bottom()));
            p.drawLine(QPointF(crop.left(), y), QPointF(crop.right(), y));
        }

        // Frame: dark outline + light line so it reads on any image.
        p.setBrush(Qt::NoBrush);
        p.setPen(QPen(QColor(0, 0, 0, 160), 3.0));
        p.drawRect(crop);
        p.setPen(QPen(QColor(255, 255, 255, 230), 1.5));
        p.drawRect(crop);

        // Handles at the corners and edge centres.
        const QColor handleFill = palette().color(QPalette::Highlight);
        p.setPen(QPen(Qt::white, 1.0));
        p.setBrush(handleFill);
        const double h = 7.0;
        const QPointF points[] = {
            crop.topLeft(), crop.topRight(), crop.bottomLeft(), crop.bottomRight(),
            QPointF(crop.center().x(), crop.top()), QPointF(crop.center().x(), crop.bottom()),
            QPointF(crop.left(), crop.center().y()), QPointF(crop.right(), crop.center().y()),
        };
        for (const QPointF& pt : points) {
            p.drawRect(QRectF(pt.x() - h / 2, pt.y() - h / 2, h, h));
        }
    }

    void mousePressEvent(QMouseEvent* e) override {
        if (e->button() != Qt::LeftButton || !isEnabled()) {
            return;
        }
        m_drag = hit(e->position());
        if (m_drag != 0) {
            if (dragStarted) {
                dragStarted();
            }
        }
    }

    void mouseMoveEvent(QMouseEvent* e) override {
        if (m_drag == 0) {
            updateCursor(hit(e->position()));
            return;
        }
        const QRectF img = imageRect();
        if (img.width() <= 0 || img.height() <= 0) {
            return;
        }
        const QPointF pos = e->position();
        std::array<double, 4> next = m_edges;
        if (m_drag & Left) {
            next[0] = snap((pos.x() - img.left()) / img.width() * 100.0);
        }
        if (m_drag & Top) {
            next[1] = snap((pos.y() - img.top()) / img.height() * 100.0);
        }
        if (m_drag & Right) {
            next[2] = snap((img.right() - pos.x()) / img.width() * 100.0);
        }
        if (m_drag & Bottom) {
            next[3] = snap((img.bottom() - pos.y()) / img.height() * 100.0);
        }
        if (next != m_edges) {
            m_edges = next;
            update();
            if (edgesChanged) {
                edgesChanged(next);
            }
        }
    }

    void mouseReleaseEvent(QMouseEvent* e) override {
        if (e->button() != Qt::LeftButton || m_drag == 0) {
            return;
        }
        m_drag = 0;
        updateCursor(hit(e->position()));
        if (dragFinished) {
            dragFinished();
        }
    }

    void leaveEvent(QEvent*) override {
        if (m_drag == 0) {
            unsetCursor();
        }
    }

private:
    QRectF imageRect() const {
        if (m_image.isNull()) {
            return {};
        }
        const QRectF area = QRectF(rect()).adjusted(8, 8, -8, -8);
        const QSizeF size = QSizeF(m_image.size()).scaled(area.size(), Qt::KeepAspectRatio);
        return {area.center().x() - size.width() / 2, area.center().y() - size.height() / 2, size.width(),
                size.height()};
    }

    QRectF cropRect(const QRectF& img) const {
        const double l = img.left() + img.width() * m_edges[0] / 100.0;
        const double t = img.top() + img.height() * m_edges[1] / 100.0;
        const double r = img.right() - img.width() * m_edges[2] / 100.0;
        const double b = img.bottom() - img.height() * m_edges[3] / 100.0;
        return QRectF(QPointF(l, t), QPointF(std::max(l, r), std::max(t, b)));
    }

    int hit(const QPointF& pos) const {
        const QRectF img = imageRect();
        if (img.isEmpty()) {
            return 0;
        }
        const QRectF c = cropRect(img);
        const bool inY = pos.y() >= c.top() - kGrab && pos.y() <= c.bottom() + kGrab;
        const bool inX = pos.x() >= c.left() - kGrab && pos.x() <= c.right() + kGrab;
        int mask = 0;
        if (inY && std::abs(pos.x() - c.left()) <= kGrab) {
            mask |= Left;
        } else if (inY && std::abs(pos.x() - c.right()) <= kGrab) {
            mask |= Right;
        }
        if (inX && std::abs(pos.y() - c.top()) <= kGrab) {
            mask |= Top;
        } else if (inX && std::abs(pos.y() - c.bottom()) <= kGrab) {
            mask |= Bottom;
        }
        return mask;
    }

    void updateCursor(int mask) {
        if (mask == (Left | Top) || mask == (Right | Bottom)) {
            setCursor(Qt::SizeFDiagCursor);
        } else if (mask == (Right | Top) || mask == (Left | Bottom)) {
            setCursor(Qt::SizeBDiagCursor);
        } else if (mask & (Left | Right)) {
            setCursor(Qt::SizeHorCursor);
        } else if (mask & (Top | Bottom)) {
            setCursor(Qt::SizeVerCursor);
        } else {
            unsetCursor();
        }
    }

    double snap(double percent) const {
        const double step = m_step > 0.0 ? m_step : 0.5;
        const double v = std::round(percent / step) * step;
        return std::clamp(v, 0.0, m_max);
    }

    QImage m_image;
    std::array<double, 4> m_edges{};
    double m_max = 45.0;
    double m_step = 0.5;
    int m_drag = 0;
};

CropDialog::CropDialog(Bridge* bridge, quint64 imageId, QWidget* parent)
    : QDialog(parent), m_bridge(bridge), m_imageId(imageId) {
    setWindowTitle(T("Crop image"));
    setWindowIcon(QIcon::fromTheme(QStringLiteral("transform-crop")));

    auto* root = new QVBoxLayout(this);

    m_missing = new KMessageWidget(T("The image is no longer in the pool."), this);
    m_missing->setMessageType(KMessageWidget::Warning);
    m_missing->setCloseButtonVisible(false);
    m_missing->setVisible(false);
    root->addWidget(m_missing);

    m_preview = new CropPreview(this);
    m_preview->setImage(m_bridge->imageThumbnail(imageId, 900, 700));
    m_preview->setToolTip(T("Drag the edges of the frame in the preview or use the sliders."));
    root->addWidget(m_preview, 1);

    root->addWidget(sectionLabel(T("Crop source image"), this));
    auto* form = new QFormLayout;
    form->setFieldGrowthPolicy(QFormLayout::AllNonFixedFieldsGrow);
    const QString labels[4] = {T("Left:"), T("Top:"), T("Right:"), T("Bottom:")};
    for (int i = 0; i < 4; ++i) {
        auto* row = new QHBoxLayout;
        auto* slider = new QSlider(Qt::Horizontal, this);
        slider->setToolTip(T("Share of the image cut away at this edge"));
        auto* spin = new QDoubleSpinBox(this);
        spin->setDecimals(1);
        spin->setSuffix(QStringLiteral(" %"));
        spin->setKeyboardTracking(false);
        spin->setToolTip(slider->toolTip());
        row->addWidget(slider, 1);
        row->addWidget(spin);
        form->addRow(labels[i], row);
        m_sliders.at(static_cast<size_t>(i)) = slider;
        m_spins.at(static_cast<size_t>(i)) = spin;

        groupSliderUndo(slider, m_bridge);
        connect(slider, &QSlider::valueChanged, this, [this, i](int v) { applyEdge(i, v * m_step); });
        connect(spin, &QDoubleSpinBox::valueChanged, this, [this, i](double v) { applyEdge(i, v); });
    }
    root->addLayout(form);

    auto* hint = new QLabel(T("Applies to every use of the image and changes its aspect ratio."), this);
    hint->setWordWrap(true);
    hint->setEnabled(false); // dimmed like egui's small hint text
    root->addWidget(hint);

    auto* buttons = new QDialogButtonBox(QDialogButtonBox::Close, this);
    m_reset = buttons->addButton(T("Reset crop"), QDialogButtonBox::ResetRole);
    m_reset->setIcon(QIcon::fromTheme(QStringLiteral("edit-reset")));
    connect(m_reset, &QPushButton::clicked, this, [this] {
        m_bridge->query("output.reset_crop", QJsonObject{{QStringLiteral("image_id"), static_cast<qint64>(m_imageId)}});
        m_bridge->notifyIfChanged();
    });
    connect(buttons, &QDialogButtonBox::rejected, this, &QDialog::reject);
    root->addWidget(buttons);

    m_preview->dragStarted = [this] { m_bridge->action(QJsonValue(QStringLiteral("BeginGesture"))); };
    m_preview->edgesChanged = [this](const std::array<double, 4>& edges) { applyEdges(edges); };
    m_preview->dragFinished = [this] { m_bridge->action(QJsonValue(QStringLiteral("EndGesture"))); };

    connect(m_bridge, &Bridge::changed, this, &CropDialog::refresh);
    refresh();
}

void CropDialog::refresh() {
    const QJsonObject info =
        m_bridge->queryObject("output.crop", QJsonObject{{QStringLiteral("image_id"), static_cast<qint64>(m_imageId)}});
    const bool found = info.value(QStringLiteral("found")).toBool();
    m_missing->setVisible(!found);
    m_preview->setEnabled(found);
    m_reset->setEnabled(found && info.value(QStringLiteral("cropped")).toBool());
    for (QSlider* s : m_sliders) {
        s->setEnabled(found);
    }
    for (QDoubleSpinBox* s : m_spins) {
        s->setEnabled(found);
    }
    if (!found) {
        return;
    }
    const QString name = info.value(QStringLiteral("name")).toString();
    setWindowTitle(name.isEmpty() ? T("Crop image") : T("Crop image") + QStringLiteral(" — ") + name);

    m_max = info.value(QStringLiteral("max")).toDouble(45.0);
    m_step = info.value(QStringLiteral("step")).toDouble(0.5);
    if (m_step <= 0.0) {
        m_step = 0.5;
    }
    const QJsonArray edges = info.value(QStringLiteral("edges")).toArray();
    for (size_t i = 0; i < 4; ++i) {
        m_edges.at(i) = edges.at(static_cast<qsizetype>(i)).toDouble(0.0);
    }
    m_preview->setLimits(m_max, m_step);
    m_preview->setEdges(m_edges);

    const int ticks = static_cast<int>(std::lround(m_max / m_step));
    for (size_t i = 0; i < 4; ++i) {
        QSlider* slider = m_sliders.at(i);
        QDoubleSpinBox* spin = m_spins.at(i);
        {
            const QSignalBlocker block(slider);
            slider->setRange(0, ticks);
            slider->setPageStep(std::max(1, ticks / 9));
            slider->setValue(static_cast<int>(std::lround(m_edges.at(i) / m_step)));
        }
        {
            const QSignalBlocker block(spin);
            spin->setRange(0.0, m_max);
            spin->setSingleStep(m_step);
            spin->setValue(m_edges.at(i));
        }
    }
}

void CropDialog::applyEdge(int index, double percent) {
    std::array<double, 4> next = m_edges;
    next.at(static_cast<size_t>(std::clamp(index, 0, 3))) = percent;
    applyEdges(next);
}

void CropDialog::applyEdges(const std::array<double, 4>& edges) {
    if (edges == m_edges) {
        return;
    }
    QJsonArray list;
    for (double e : edges) {
        list.append(e);
    }
    m_edges = edges;
    m_bridge->query("output.set_crop_edges",
                    QJsonObject{{QStringLiteral("image_id"), static_cast<qint64>(m_imageId)}, {QStringLiteral("edges"), list}});
    m_bridge->notifyIfChanged();
}

} // namespace lumaprint
