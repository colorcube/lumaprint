// Sheet layout settings (egui section "2. Sheet layout"): layout type, the settings of each
// layout kind (standard, template, gallery wrap, panorama, gang sheet) and frame lines.
// Values come from the `layout_panel` view model; edits go through the `layout.*` operations
// (crates/shell/src/vm/layout.rs) and the standard-layout shell actions.
#pragma once

#include "Bridge.h"

#include <QJsonObject>
#include <QWidget>

class QButtonGroup;
class QCheckBox;
class QComboBox;
class QFormLayout;
class QLabel;
class QPushButton;
class QRadioButton;
class QStackedWidget;
class QToolButton;

namespace lumaprint {

class ColorButton;
class LengthSpin;

class LayoutPanel : public QWidget {
    Q_OBJECT
public:
    explicit LayoutPanel(Bridge* bridge, QWidget* parent = nullptr);

signals:
    void openTemplateStudio(bool editCurrent);

private:
    /// "Frame line:" and "Frame color:" rows; the same rows exist in three layout pages.
    struct FrameLineRows {
        QFormLayout* form = nullptr;
        QCheckBox* enabled = nullptr;
        LengthSpin* width = nullptr;
        QWidget* colorRow = nullptr;
        ColorButton* pick = nullptr;
        QComboBox* combo = nullptr;
        QToolButton* add = nullptr;
        QToolButton* remove = nullptr;
    };
    /// Portrait / landscape radio buttons.
    struct OrientationRow {
        QWidget* row = nullptr;
        QRadioButton* portrait = nullptr;
        QRadioButton* landscape = nullptr;
    };

    void refresh();
    QWidget* buildStandard();
    QWidget* buildTemplate();
    QWidget* buildGallery();
    QWidget* buildPanorama();
    QWidget* buildGang();
    void addFrameLineRows(QFormLayout* form, FrameLineRows& rows);
    OrientationRow makeOrientationRow();
    void refreshFrameLine(FrameLineRows& rows, const QJsonObject& vm, const QJsonObject& spec);
    static void refreshOrientation(OrientationRow& row, const QJsonObject& spec);
    void refreshStandard(const QJsonObject& vm, const QJsonObject& spec);
    void refreshTemplate(const QJsonObject& vm, const QJsonObject& spec);
    void refreshGallery(const QJsonObject& vm, const QJsonObject& spec);
    void refreshPanorama(const QJsonObject& spec);
    void refreshGang(const QJsonObject& vm, const QJsonObject& spec);

    /// Runs the panel operation `layout.<name>` and refreshes all views.
    void op(const char* name, const QJsonValue& args = QJsonValue());
    /// Merges a partial spec into the active sheet's layout (`layout.patch`).
    void patch(const QJsonObject& partial);
    LengthSpin* lengthSpin(double minMm, double maxMm);

    Bridge* m_bridge;
    QString m_unit = QStringLiteral("Mm");
    int m_activePage = 0;
    bool m_refreshing = false;

    // Common
    QLabel* m_kindLabel = nullptr;
    QButtonGroup* m_typeGroup = nullptr;
    QPushButton* m_applyAll = nullptr;
    QStackedWidget* m_stack = nullptr;

    // Standard
    QFormLayout* m_stdForm = nullptr;
    OrientationRow m_stdOrientation;
    QComboBox* m_stdBorderless = nullptr;
    QCheckBox* m_stdFitToPaper = nullptr;
    QButtonGroup* m_stdCentering = nullptr;
    QWidget* m_stdCenteringRow = nullptr;
    QButtonGroup* m_stdCriterion = nullptr;
    QWidget* m_stdCriterionRow = nullptr;
    QToolButton* m_stdOriginal = nullptr;
    QWidget* m_stdTopBottomRow = nullptr;
    QWidget* m_stdLeftRightRow = nullptr;
    LengthSpin* m_stdMargin[4] = {nullptr, nullptr, nullptr, nullptr}; // top, bottom, left, right
    QComboBox* m_stdFramePreset = nullptr;
    QWidget* m_stdSizeRow = nullptr;
    LengthSpin* m_stdWidth = nullptr;
    LengthSpin* m_stdHeight = nullptr;
    QWidget* m_stdPositionRow = nullptr;
    LengthSpin* m_stdX = nullptr;
    LengthSpin* m_stdY = nullptr;
    QCheckBox* m_stdKeepAspect = nullptr;
    FrameLineRows m_stdFrame;

    // Template
    QComboBox* m_tplCombo = nullptr;
    OrientationRow m_tplOrientation;
    QCheckBox* m_tplShowFull = nullptr;
    QCheckBox* m_tplCutMarks = nullptr;
    QComboBox* m_tplCaption = nullptr;
    FrameLineRows m_tplFrame;

    // Gallery wrap
    QLabel* m_gwRequired = nullptr;
    LengthSpin* m_gwWidth = nullptr;
    LengthSpin* m_gwHeight = nullptr;
    LengthSpin* m_gwDepth = nullptr;
    LengthSpin* m_gwBack = nullptr;
    QComboBox* m_gwEffect = nullptr;
    QCheckBox* m_gwCutMarks = nullptr;

    // Panorama
    LengthSpin* m_panoWidth = nullptr;

    // Gang sheet
    OrientationRow m_gangOrientation;
    LengthSpin* m_gangMargin = nullptr;
    LengthSpin* m_gangGap = nullptr;
    QCheckBox* m_gangRotate = nullptr;
    QCheckBox* m_gangCutMarks = nullptr;
    FrameLineRows m_gangFrame;
    QLabel* m_gangSizeLabel = nullptr;
    QComboBox* m_gangPreset = nullptr;
    LengthSpin* m_gangWidth = nullptr;
    LengthSpin* m_gangHeight = nullptr;
    QCheckBox* m_gangKeepAspect = nullptr;
    QPushButton* m_gangPack = nullptr;
};

} // namespace lumaprint
