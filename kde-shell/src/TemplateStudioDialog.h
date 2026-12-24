// Two-stage template studio (egui template studio modal): stage 1 grid & bento wizard, stage 2
// free slot editor. The studio state lives in Rust (lumaprint_shell::studio); this dialog shows
// it (query "studio", "studio_paper") and sends every change as a `Studio` shell action.
#pragma once

#include "Bridge.h"

#include <QDialog>
#include <QJsonObject>
#include <QPointF>
#include <QRectF>
#include <QWidget>

#include <functional>

class QCheckBox;
class QComboBox;
class QDialogButtonBox;
class QFormLayout;
class QGroupBox;
class QLabel;
class QLineEdit;
class QPushButton;
class QRadioButton;
class QSpinBox;
class QStackedWidget;

namespace lumaprint {

class LengthSpin;

/// Interactive sheet preview of the template studio: stage 1 cell (drag) selection, stage 2
/// slot move/resize with magnet snapping. Pointer input goes to Rust as `Studio` actions in
/// sheet millimetres; the preview itself only paints the state it was given.
class TemplateStudioPreview : public QWidget {
    Q_OBJECT
public:
    explicit TemplateStudioPreview(Bridge* bridge, QWidget* parent = nullptr);

    /// The studio state (query "studio"), paper size and printable area in mm, ruler settings.
    void setModel(const QJsonObject& state, const QRectF& paperMm, const QRectF& printableMm, bool showRulers,
                  const QString& unit);

    QSize sizeHint() const override;
    QSize minimumSizeHint() const override;

protected:
    void paintEvent(QPaintEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void mouseMoveEvent(QMouseEvent* event) override;
    void mouseReleaseEvent(QMouseEvent* event) override;
    void leaveEvent(QEvent* event) override;

private:
    /// Sheet rectangle on screen and pixels per millimetre for the current widget size.
    void geometry(QRectF* sheet, double* scale) const;
    QPointF toMm(const QPointF& pos) const;
    QRectF mmToScreen(const QRectF& mm, const QRectF& sheet, double scale) const;
    /// Drag kind (lumaprint_shell::drag::FreeSlotDragKind name) under the pointer, or empty.
    QString freeHitKind(const QPointF& pos) const;
    void updateCursor();

    void paintRulers(QPainter& p, const QRectF& sheet, double scale) const;
    void paintStage1(QPainter& p, const QRectF& sheet, double scale) const;
    void paintStage2(QPainter& p, const QRectF& sheet, double scale) const;
    void paintSlotText(QPainter& p, const QRectF& r, int index, const QRectF& slotMm, bool free) const;

    Bridge* m_bridge;
    QJsonObject m_state;
    QRectF m_paper{0, 0, 210, 297};
    QRectF m_printable{0, 0, 210, 297};
    bool m_showRulers = false;
    QString m_unit = QStringLiteral("Mm");

    bool m_pressed = false;
    bool m_dragging = false;
    QPointF m_pressPos;
    bool m_pressShift = false;
    QPointF m_hoverPos;
    bool m_hovering = false;
};

class TemplateStudioDialog : public QDialog {
    Q_OBJECT
public:
    TemplateStudioDialog(Bridge* bridge, QWidget* parent = nullptr);

private:
    void buildStage1(QWidget* page);
    void buildStage2(QWidget* page);
    void refresh();
    /// Sends the edited state (form fields) as `Studio {"SetState": state}`.
    void sendState(const QJsonObject& state);
    void studioOp(const char* op);
    void studioOp(const char* op, const QJsonValue& payload);
    /// Modifies the selected free slot of the current state and sends it.
    void editSelectedSlot(const std::function<void(QJsonObject&)>& edit);
    int slotCount() const;

    Bridge* m_bridge;
    QJsonObject m_state;
    QRectF m_paper;
    QRectF m_printable;
    QString m_paperKey;

    // Header
    QLineEdit* m_name = nullptr;
    QRadioButton* m_portrait = nullptr;
    QRadioButton* m_landscape = nullptr;
    QLabel* m_stepBadge = nullptr;

    QStackedWidget* m_stages = nullptr;
    TemplateStudioPreview* m_preview = nullptr;

    // Stage 1
    QSpinBox* m_rows = nullptr;
    QSpinBox* m_cols = nullptr;
    QCheckBox* m_linkMargins = nullptr;
    QFormLayout* m_gridForm = nullptr;
    QWidget* m_marginAllRow = nullptr;
    QWidget* m_marginTbRow = nullptr;
    QWidget* m_marginLrRow = nullptr;
    LengthSpin* m_marginAll = nullptr;
    LengthSpin* m_marginTop = nullptr;
    LengthSpin* m_marginBottom = nullptr;
    LengthSpin* m_marginLeft = nullptr;
    LengthSpin* m_marginRight = nullptr;
    LengthSpin* m_gapH = nullptr;
    LengthSpin* m_gapV = nullptr;
    QPushButton* m_merge = nullptr;
    QPushButton* m_split = nullptr;
    QPushButton* m_toggleEmpty = nullptr;

    // Stage 2
    QCheckBox* m_snap = nullptr;
    QGroupBox* m_inspector = nullptr;
    QStackedWidget* m_inspectorStack = nullptr;
    LengthSpin* m_slotX = nullptr;
    LengthSpin* m_slotY = nullptr;
    LengthSpin* m_slotW = nullptr;
    LengthSpin* m_slotH = nullptr;
    QPushButton* m_deleteSlot = nullptr;

    // Common
    QCheckBox* m_cutMarks = nullptr;
    QComboBox* m_caption = nullptr;
    QLabel* m_status = nullptr;
    QPushButton* m_save = nullptr;
};

} // namespace lumaprint
