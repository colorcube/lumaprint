#include "ImageIcons.h"

#include <KColorScheme>

#include <QGuiApplication>
#include <QIconEngine>
#include <QPainter>
#include <QPainterPath>
#include <QPalette>
#include <QPixmap>

#include <algorithm>

namespace lumaprint {

namespace {

constexpr double kGrid = 22.0;

/// A small landscape (two peaks and a sun) inside `r`, as in Breeze's image icons.
void drawScene(QPainter* p, const QRectF& r, const QColor& fg) {
    QPainterPath peaks;
    peaks.moveTo(r.left(), r.bottom());
    peaks.lineTo(r.left() + r.width() * 0.38, r.top() + r.height() * 0.42);
    peaks.lineTo(r.left() + r.width() * 0.58, r.top() + r.height() * 0.68);
    peaks.lineTo(r.left() + r.width() * 0.74, r.top() + r.height() * 0.52);
    peaks.lineTo(r.right(), r.bottom());
    peaks.closeSubpath();
    p->setPen(Qt::NoPen);
    p->setBrush(fg);
    p->drawPath(peaks);
    const double sun = std::min(r.width(), r.height()) * 0.17;
    p->drawEllipse(QPointF(r.left() + r.width() * 0.78, r.top() + r.height() * 0.28), sun, sun);
}

class ImageIconEngine : public QIconEngine {
public:
    explicit ImageIconEngine(ImageIconKind kind) : m_kind(kind) {}

    QIconEngine* clone() const override { return new ImageIconEngine(m_kind); }
    QString key() const override { return QStringLiteral("lumaprint-image-action"); }

    void paint(QPainter* p, const QRect& rect, QIcon::Mode mode, QIcon::State) override {
        const QPalette pal = QGuiApplication::palette();
        const bool disabled = mode == QIcon::Disabled;
        const QColor fg = disabled ? pal.color(QPalette::Disabled, QPalette::WindowText)
                                   : pal.color(QPalette::WindowText);
        QColor faint = fg;
        faint.setAlphaF(0.28);

        p->save();
        p->setRenderHint(QPainter::Antialiasing);
        const double s = std::min(rect.width(), rect.height()) / kGrid;
        p->translate(QRectF(rect).center() - QPointF(kGrid * s / 2, kGrid * s / 2));
        p->scale(s, s);
        const QPen framePen(fg, 1.0, Qt::SolidLine, Qt::SquareCap, Qt::MiterJoin);

        switch (m_kind) {
        case ImageIconKind::Fit: {
            // Square frame; the landscape image spans its width, empty bars above and below.
            const QRectF frame(3.5, 3.5, 15, 15);
            const QRectF image(frame.left(), 6.5, frame.width(), 9);
            p->setPen(Qt::NoPen);
            p->setBrush(faint);
            p->drawRect(image);
            drawScene(p, image.adjusted(1, 1.5, -1, 0), fg);
            p->setPen(framePen);
            p->setBrush(Qt::NoBrush);
            p->drawRect(frame);
            break;
        }
        case ImageIconKind::Fill: {
            // The same frame; the image is taller than the frame and overflows it left and right.
            const QRectF frame(5.5, 3.5, 11, 15);
            const QRectF image(0.5, frame.top(), 21, frame.height());
            QColor outside = fg;
            outside.setAlphaF(0.14);
            p->setPen(Qt::NoPen);
            p->setBrush(outside);
            p->drawRect(image);
            p->save();
            p->setClipRect(frame);
            p->setBrush(faint);
            p->drawRect(image);
            drawScene(p, image.adjusted(1, 5, -1, 0), fg);
            p->restore();
            QPen dashed(fg, 1.0, Qt::DashLine, Qt::FlatCap);
            dashed.setDashPattern({1.5, 1.5});
            p->setPen(dashed);
            p->setBrush(Qt::NoBrush);
            p->drawRect(image);
            p->setPen(framePen);
            p->drawRect(frame);
            break;
        }
        case ImageIconKind::RemoveFromSlot: {
            // A picture with a minus badge at the lower right (insert-image has a plus there).
            const QRectF picture(2.5, 3.5, 14, 12);
            p->setPen(framePen);
            p->setBrush(Qt::NoBrush);
            p->drawRect(picture);
            drawScene(p, picture.adjusted(1.5, 2, -1.5, -1.5), fg);
            const QColor badge = disabled ? fg
                                          : KColorScheme(QPalette::Active, KColorScheme::Window)
                                                .foreground(KColorScheme::NegativeText)
                                                .color();
            const QPointF c(16.5, 16.5);
            p->setPen(QPen(pal.color(QPalette::Window), 1.0));
            p->setBrush(badge);
            p->drawEllipse(c, 4.75, 4.75);
            p->setPen(QPen(pal.color(QPalette::Window), 1.5, Qt::SolidLine, Qt::FlatCap));
            p->drawLine(QPointF(c.x() - 2.5, c.y()), QPointF(c.x() + 2.5, c.y()));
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
    ImageIconKind m_kind;
};

} // namespace

QIcon imageActionIcon(ImageIconKind kind) {
    return QIcon(new ImageIconEngine(kind));
}

} // namespace lumaprint
