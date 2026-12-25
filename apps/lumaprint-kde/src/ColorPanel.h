// Colour management and ABW settings (egui section 3).
#pragma once

#include "Bridge.h"

#include <QJsonObject>
#include <QStringList>
#include <QWidget>

class QButtonGroup;
class QCheckBox;
class QComboBox;
class QFormLayout;
class QLabel;
class QRadioButton;
class QSlider;
class QSpinBox;
class QToolButton;
class QVBoxLayout;

namespace lumaprint {

/// The 2D toning wheel of Advanced B&W: drag the dot to set the horizontal (green – magenta)
/// and vertical (blue – yellow) toning, each in `-range..range`. Arrow keys move it by one.
class AbwWheel : public QWidget {
    Q_OBJECT
public:
    explicit AbwWheel(QWidget* parent = nullptr);

    void setRange(int range);
    void setCoords(int x, int y);

    QSize sizeHint() const override;
    QSize minimumSizeHint() const override;

signals:
    /// A drag started / ended (one undo step in between).
    void dragStarted();
    void dragFinished();
    /// The user moved the dot to (x, y) (not emitted for setCoords()).
    void moved(int x, int y);

protected:
    void paintEvent(QPaintEvent* event) override;
    void mousePressEvent(QMouseEvent* event) override;
    void mouseMoveEvent(QMouseEvent* event) override;
    void mouseReleaseEvent(QMouseEvent* event) override;
    void keyPressEvent(QKeyEvent* event) override;

private:
    QPointF center() const;
    void pick(const QPointF& pos);
    void emitIfMoved(int x, int y);

    static constexpr double kRadius = 60.0;
    int m_range = 75;
    int m_x = 0;
    int m_y = 0;
    bool m_dragging = false;
};

class ColorPanel : public QWidget {
    Q_OBJECT
public:
    explicit ColorPanel(Bridge* bridge, QWidget* parent = nullptr);

private:
    void build();
    void refresh();
    void refreshModes(const QJsonObject& vm);
    void refreshAbw(const QJsonObject& abw);
    void refreshSoftproof(const QJsonObject& sp);
    /// Runs the panel operation `color.<name>` and refreshes even if nothing changed (so
    /// widgets that did not lead to a change snap back to the model state).
    void op(const char* name, const QJsonObject& args);
    void browseIcc();
    /// Slider with a spin box for an ABW value `field`.
    QWidget* abwSlider(const QString& field, QSlider** slider, QSpinBox** spin);

    Bridge* m_bridge;
    QString m_browseDir;

    // Colour management.
    QWidget* m_cmGroup = nullptr; // body of the colour management section
    QFormLayout* m_form = nullptr;
    QRadioButton* m_viewNormal = nullptr;
    QRadioButton* m_viewAdvanced = nullptr;
    QWidget* m_modeBox = nullptr;
    QVBoxLayout* m_modeLayout = nullptr;
    QButtonGroup* m_modeGroup = nullptr;
    QStringList m_modeKeys;
    QLabel* m_summaryLabel = nullptr;
    QWidget* m_summaryRow = nullptr;
    QLabel* m_summaryIcon = nullptr;
    QLabel* m_summaryText = nullptr;
    QToolButton* m_summaryChoose = nullptr;
    QComboBox* m_printerSpace = nullptr;
    QWidget* m_iccAutoRow = nullptr;
    QRadioButton* m_iccAuto = nullptr;
    QRadioButton* m_iccManual = nullptr;
    QWidget* m_iccManualRow = nullptr;
    QComboBox* m_iccCombo = nullptr;
    QToolButton* m_iccBrowse = nullptr;
    QLabel* m_activeProfile = nullptr;
    QComboBox* m_intent = nullptr;
    QCheckBox* m_bpc = nullptr;
    QWidget* m_noteRow = nullptr;
    QLabel* m_noteIcon = nullptr;
    QLabel* m_noteText = nullptr;
    QWidget* m_driverRow = nullptr;
    QLabel* m_driverIcon = nullptr;
    QLabel* m_driverText = nullptr;
    QComboBox* m_sharpening = nullptr;
    QCheckBox* m_dithering = nullptr;

    // Advanced B&W.
    class Section* m_abwGroup = nullptr;
    QButtonGroup* m_presetGroup = nullptr;
    QStringList m_presetKeys;
    QWidget* m_presetBox = nullptr;
    QComboBox* m_midtone = nullptr;
    AbwWheel* m_wheel = nullptr;
    QSpinBox* m_wheelX = nullptr;
    QSpinBox* m_wheelY = nullptr;
    QSlider* m_brightness = nullptr;
    QSpinBox* m_brightnessSpin = nullptr;
    QSlider* m_contrast = nullptr;
    QSpinBox* m_contrastSpin = nullptr;
    QSlider* m_shadow = nullptr;
    QSpinBox* m_shadowSpin = nullptr;
    QSlider* m_highlight = nullptr;
    QSpinBox* m_highlightSpin = nullptr;
    QSlider* m_density = nullptr;
    QSpinBox* m_densitySpin = nullptr;
    QComboBox* m_highlightShift = nullptr;

    // Soft proof.
    QCheckBox* m_spEnabled = nullptr;
    QCheckBox* m_spPaperWhite = nullptr;
    QComboBox* m_spLight = nullptr;
    QCheckBox* m_spGamut = nullptr;
};

} // namespace lumaprint
