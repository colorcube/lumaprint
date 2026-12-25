// The sheet canvas of lumaprint-kde: a QOpenGLWindow of its own, embedded with
// QWidget::createWindowContainer.
//
// Second colour context (as in LumaView): the main window and its widgets stay sRGB, while this
// surface is tagged with the display colour space (QSurfaceFormat::setColorSpace: sRGB,
// Display P3 or Adobe RGB). The sheet preview arrives from Rust as 16-bit RGBA already
// converted into that space and is uploaded as a GL_RGBA16 texture; KWin maps it to the
// monitor. Guides, handles and labels are drawn on top with QPainter.
#pragma once

#include "Bridge.h"

#include <QColorSpace>
#include <QElapsedTimer>
#include <QHash>
#include <QJsonArray>
#include <QJsonObject>
#include <QOpenGLExtraFunctions>
#include <QOpenGLTextureBlitter>
#include <QOpenGLWindow>
#include <QPalette>
#include <QPointF>
#include <QRectF>
#include <QTimer>

#include <optional>

namespace lumaprint {

/// A point on a sheet in millimetres.
struct SheetPoint {
    int page = 0;
    double xMm = 0.0;
    double yMm = 0.0;
};

class CanvasWindow : public QOpenGLWindow, protected QOpenGLExtraFunctions {
    Q_OBJECT
public:
    CanvasWindow(Bridge* bridge, const QColorSpace& space);
    ~CanvasWindow() override;

    /// The colour space the surface really got (sRGB when the platform ignores the request).
    QColorSpace appliedColorSpace() const { return m_appliedSpace; }
    QColorSpace requestedColorSpace() const { return m_requestedSpace; }

    // --- zoom (single sheet) and overview size ---------------------------------------
    void zoomIn();
    void zoomOut();
    void fitToWindow();
    void actualSize();
    /// Zoom factor of the real paper size (1.0 = 100 %), or Fit.
    void setRealFactor(double factor);
    bool isFit() const { return m_fit; }
    double realFactor() const;
    QString zoomLabel() const;
    /// Logical pixels per millimetre for 100 % (calibration or monitor size).
    void setPixelsPerMm(double ppm);

    /// Colours of the GUI (text, highlight) for labels and selection drawn on the canvas.
    void setUiPalette(const QPalette& palette);

    /// The sheet point under a position in window coordinates (logical px), if any.
    std::optional<SheetPoint> sheetPointAt(const QPointF& pos) const;
    /// Whether a position is on the "new sheet" card of the overview.
    bool isOnAddCard(const QPointF& pos) const;
    /// Highlight for a drag over the canvas: payload kind "image" / "slot" / "files", or
    /// empty to clear.
    void setDropHover(const QString& kind, const QPointF& pos, int srcPage = -1, int srcSlot = -1);

    /// Drag events over the canvas (also forwarded from its window container). Drags that are
    /// not LumaPrint payloads or files, such as a dock being moved, go on to `fallback`.
    // forward: hand drags this canvas cannot use (moving a dock) to the main window. Off for
    // events Qt already delivered to a widget: those reach the main window by propagation.
    bool handleDragEvent(QEvent* ev, bool forward = true);
    void setDragFallback(class QWidget* fallback) { m_dragFallback = fallback; }

    /// A notice floating over the top of the canvas, drawn like a KMessageWidget (`accent`:
    /// colour of the message type). It is part of the canvas because a widget cannot be
    /// stacked above the native canvas window reliably.
    void showNotice(bool error, const QString& text, const QColor& accent);
    void hideNotice();

    /// Re-reads the model (called on Bridge::changed()).
    void refreshFromModel();
    /// Saves the next frame as PNG (developer aid): read back before the buffer swap, since
    /// the back buffer is undefined afterwards on Wayland.
    void requestSnapshot(const QString& path);

signals:
    void zoomChanged();
    /// Double-click on an image: open the crop dialog.
    void cropRequested(quint64 imageId);
    /// Right-click on a frame (`context` from the "context" canvas event) or on a sheet card
    /// in the overview (`context` empty, `page` set).
    void contextMenuRequested(const QJsonObject& context, int page, const QPoint& globalPos);
    /// Key events that the main window handles (shortcuts of its actions).
    void keyForwarded(QKeyEvent* event);
    /// A drag and drop operation with this payload (DragPayload JSON) starts.
    void dragRequested(const QJsonObject& payload);
    void surfaceColorSpaceKnown(const QColorSpace& applied);
    /// The notice was closed with a click.
    void noticeClosed();
    /// Image files or folders from a file manager were dropped: onto slot `slot` of sheet
    /// `page` (slot -1: anywhere on the sheet), or onto the "new sheet" card (page -1).
    void filesDropped(const QStringList& paths, int page, int slot);

protected:
    void initializeGL() override;
    void paintGL() override;
    bool event(QEvent* ev) override;
    void mousePressEvent(QMouseEvent* event) override;
    void mouseMoveEvent(QMouseEvent* event) override;
    void mouseReleaseEvent(QMouseEvent* event) override;
    void mouseDoubleClickEvent(QMouseEvent* event) override;
    void wheelEvent(QWheelEvent* event) override;
    void keyPressEvent(QKeyEvent* event) override;
    void keyReleaseEvent(QKeyEvent* event) override;

private:
    bool forwardDrag(QEvent* ev);
    void paintNotice(class QPainter& p);
    QString m_noticeText;
    bool m_noticeError = false;
    QColor m_noticeAccent;
    QRectF m_noticeRect;
    class QWidget* m_dragFallback = nullptr;
    bool m_forwardingDrag = false;

    struct SheetTexture {
        GLuint tex = 0;
        int width = 0;
        int height = 0;
        quint64 generation = 0;
        int dpi = 0;
    };
    struct Card {
        int page = 0;
        QRectF card;
        QRectF sheet;
        double scale = 1.0; // px per mm
    };

    bool overview() const;
    void layoutSingle();
    void layoutOverview();
    void updateLayout();
    void schedulePreview();
    void renderPreviews();
    void uploadTexture(SheetTexture& slot, const QImage& image);
    void releaseTextures();
    void drawSheetImage(const SheetTexture& tex, const QRectF& rect);
    void paintOverlays(class QPainter& p, int page, const QRectF& sheet, double scale,
                       const QJsonObject& solved);
    void paintScene();
    void paintRulers(QPainter& p, const QRectF& sheet, double wMm, double hMm, double scale);
    void setRealFactorAt(double factor, std::optional<QPointF> anchor);
    double mmPerPx(int page) const;
    QJsonObject pointerEvent(const char* type, const SheetPoint& sp, Qt::KeyboardModifiers mods,
                             double delta = 0.0);
    void applyCursor(const QString& name);
    QSizeF paperSize(int page) const;
    const Card* cardAt(const QPointF& pos) const;

    Bridge* m_bridge;
    QColorSpace m_requestedSpace;
    QColorSpace m_appliedSpace;
    QPalette m_palette;

    // model snapshot
    QJsonObject m_state;
    QJsonArray m_pages;
    QHash<int, QJsonObject> m_solved;
    quint64 m_modelGeneration = 0;

    // GL
    bool m_glReady = false;
    QOpenGLTextureBlitter m_blitter;
    QHash<int, SheetTexture> m_textures;
    QTimer m_previewTimer;
    int m_maxTextureSize = 4096;

    // single sheet view
    bool m_fit = true;
    double m_realFactor = 1.0;
    double m_fitScale = 1.0;       // px per mm in Fit
    double m_pixelsPerMm = 96.0 / 25.4;
    double m_frameWheel = 0.0;     // Shift + wheel deltas not yet used for a frame zoom step
    QPointF m_pan;                 // offset of the sheet centre from the canvas centre
    QRectF m_sheetRect;            // single sheet on screen
    double m_scale = 1.0;          // px per mm (single sheet)

    // overview
    double m_overviewZoom = 1.0;
    double m_overviewScroll = 0.0;
    double m_overviewContentHeight = 0.0;
    QVector<Card> m_cards;
    QRectF m_addCard;

    // pointer
    enum class Press { None, Sheet, Pan, AddCard };
    Press m_press = Press::None;
    QPointF m_pressPos;
    QPointF m_lastPos;
    std::optional<SheetPoint> m_pressSheet;
    bool m_dragStarted = false;
    bool m_internalDrag = false;
    QString m_cursorName;
    QString m_snapshotPath;

    // drop highlight
    QString m_dropKind;
    QPointF m_dropPos;
    int m_dropSrcPage = -1;
    int m_dropSrcSlot = -1;
};

} // namespace lumaprint
