#include "LayoutIcons.h"

#include <QGuiApplication>
#include <QIconEngine>
#include <QPainter>
#include <QPainterPath>
#include <QPalette>
#include <QPixmap>

namespace lumaprint {

namespace {

// The drawings use the coordinates of the egui tiles: a 40 × 30 box around (0, 0).
constexpr double kBoxW = 40.0;
constexpr double kBoxH = 30.0;

class LayoutIconEngine : public QIconEngine {
public:
    explicit LayoutIconEngine(LayoutIconKind kind) : m_kind(kind) {}

    QIconEngine* clone() const override { return new LayoutIconEngine(m_kind); }
    QString key() const override { return QStringLiteral("lumaprint-layout"); }

    void paint(QPainter* p, const QRect& rect, QIcon::Mode mode, QIcon::State state) override {
        const QPalette pal = QGuiApplication::palette();
        const bool on = state == QIcon::On;
        QColor fg = mode == QIcon::Disabled ? pal.color(QPalette::Disabled, QPalette::WindowText)
                    : on                    ? pal.color(QPalette::Highlight)
                                            : pal.color(QPalette::WindowText);
        QColor fill = fg;
        fill.setAlphaF(on ? 0.35 : 0.22);
        QColor flapFill = fg;
        flapFill.setAlphaF(0.14);
        QColor sheetColor = fg;
        sheetColor.setAlphaF(0.85);

        p->save();
        p->setRenderHint(QPainter::Antialiasing);
        const double s = std::min(rect.width() / kBoxW, rect.height() / kBoxH);
        p->translate(QRectF(rect).center());
        p->scale(s, s);
        const QPen sheetPen(sheetColor, 1.2);
        const QPen slotPen(fg, 1.3);

        auto box = [](double cx, double cy, double w, double h) {
            return QRectF(cx - w / 2, cy - h / 2, w, h);
        };
        auto sheet = [&](const QRectF& r, double radius = 2.0) {
            p->setPen(sheetPen);
            p->setBrush(Qt::NoBrush);
            p->drawRoundedRect(r, radius, radius);
        };
        auto slot = [&](const QRectF& r, double radius = 1.0) {
            p->setPen(slotPen);
            p->setBrush(fill);
            p->drawRoundedRect(r, radius, radius);
        };

        switch (m_kind) {
        case LayoutIconKind::Standard:
            sheet(box(0, 0, 22, 26));
            slot(box(0, 0, 14, 18));
            break;
        case LayoutIconKind::Template:
            sheet(box(0, 0, 24, 26));
            for (const auto& d : {QPointF(-4.2, -4.8), QPointF(4.2, -4.8), QPointF(-4.2, 4.8),
                                  QPointF(4.2, 4.8)}) {
                slot(box(d.x(), d.y(), 6.4, 7.2));
            }
            break;
        case LayoutIconKind::GalleryWrap: {
            const QRectF outer = box(0, 0, 24, 24);
            const QRectF c = box(0, 0, 13, 13);
            const QRectF flaps[] = {QRectF(QPointF(c.left(), outer.top()), QPointF(c.right(), c.top())),
                                    QRectF(QPointF(c.left(), c.bottom()), QPointF(c.right(), outer.bottom())),
                                    QRectF(QPointF(outer.left(), c.top()), QPointF(c.left(), c.bottom())),
                                    QRectF(QPointF(c.right(), c.top()), QPointF(outer.right(), c.bottom()))};
            p->setPen(sheetPen);
            p->setBrush(flapFill);
            for (const QRectF& f : flaps) {
                p->drawRect(f);
            }
            p->setPen(slotPen);
            p->setBrush(fill);
            p->drawRect(c);
            break;
        }
        case LayoutIconKind::Panorama: {
            sheet(box(0, 0, 36, 15));
            const QRectF pano = box(0, 0, 30, 9.5);
            slot(pano);
            // Mountain peaks of a panorama inside the wide frame.
            QPainterPath peaks;
            peaks.moveTo(pano.left() + 3.0, pano.bottom() - 2.0);
            peaks.lineTo(pano.left() + 9.5, pano.top() + 3.0);
            peaks.lineTo(pano.left() + 15.0, pano.bottom() - 2.0);
            peaks.moveTo(pano.left() + 13.5, pano.bottom() - 2.5);
            peaks.lineTo(pano.left() + 20.5, pano.top() + 2.5);
            peaks.lineTo(pano.right() - 3.0, pano.bottom() - 2.0);
            p->setPen(sheetPen);
            p->setBrush(Qt::NoBrush);
            p->drawPath(peaks);
            break;
        }
        case LayoutIconKind::GangSheet: {
            const QRectF sh = box(0, 0, 24, 26);
            sheet(sh);
            slot(QRectF(sh.left() + 3.0, sh.top() + 3.0, 8.0, 12.5));
            slot(QRectF(sh.left() + 13.0, sh.top() + 3.0, 8.0, 7.5));
            slot(QRectF(sh.left() + 3.0, sh.top() + 17.5, 18.0, 5.5));
            break;
        }
        }
        p->restore();
    }

    QPixmap pixmap(const QSize& size, QIcon::Mode mode, QIcon::State state) override {
        return scaledPixmap(size, mode, state, 1.0);
    }

    QPixmap scaledPixmap(const QSize& size, QIcon::Mode mode, QIcon::State state, qreal scale) override {
        QPixmap pm(size * scale);
        pm.setDevicePixelRatio(scale);
        pm.fill(Qt::transparent);
        QPainter p(&pm);
        paint(&p, QRect(QPoint(0, 0), size), mode, state);
        return pm;
    }

private:
    LayoutIconKind m_kind;
};

} // namespace

QIcon layoutTypeIcon(LayoutIconKind kind) {
    return QIcon(new LayoutIconEngine(kind));
}

} // namespace lumaprint
