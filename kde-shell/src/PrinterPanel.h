// Presets, printer settings and printer status / ink levels (egui sections ★, 1 and 4).
// The view model is `printer_panel` (crates/shell/src/vm/printer.rs); changes go through the
// `printer.*` operations there, which run engine commands.
#pragma once

#include "Bridge.h"

#include <QHash>
#include <QJsonObject>
#include <QStringList>
#include <QWidget>

class QCheckBox;
class QComboBox;
class QFormLayout;
class QGridLayout;
class QLabel;
class QLineEdit;
class QPushButton;
class QToolButton;

namespace lumaprint {

class PrinterPanel : public QWidget {
    Q_OBJECT
public:
    explicit PrinterPanel(Bridge* bridge, QWidget* parent = nullptr);

private:
    QWidget* buildPresets();
    QWidget* buildPrinter();
    QWidget* buildStatus();

    void refresh();
    void refreshPresets(const QJsonObject& vm);
    void refreshPrinter(const QJsonObject& vm);
    void refreshStatus(const QJsonObject& vm);

    /// Runs the panel operation `printer.<name>`; returns its `ok`.
    bool op(const char* name, const QJsonObject& args = QJsonObject());
    void savePreset();

    Bridge* m_bridge;

    // Presets
    QComboBox* m_presetCombo = nullptr;
    QToolButton* m_presetDelete = nullptr;
    QLineEdit* m_presetName = nullptr;
    QPushButton* m_presetSave = nullptr;

    // Printer settings
    QFormLayout* m_printerForm = nullptr;
    QLabel* m_printerLabel = nullptr;
    QComboBox* m_printerCombo = nullptr;
    QComboBox* m_mediaCombo = nullptr;
    QLabel* m_inkBadge = nullptr;
    QComboBox* m_sizeCombo = nullptr;
    QComboBox* m_sourceCombo = nullptr;
    QCheckBox* m_borderless = nullptr;
    QComboBox* m_qualityCombo = nullptr;
    QLabel* m_customInfo = nullptr;
    QToolButton* m_detailedToggle = nullptr;
    QWidget* m_detailedBox = nullptr;
    QHash<QString, QCheckBox*> m_detailed;

    // Printer status
    QLabel* m_statusSummary = nullptr;
    QLabel* m_inkEmpty = nullptr;
    QWidget* m_inkBox = nullptr;
    QGridLayout* m_inkGrid = nullptr;
    QStringList m_inkCodes;
};

} // namespace lumaprint
