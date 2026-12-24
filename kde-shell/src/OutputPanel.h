// Print and export (egui sticky footer): a Print and an Export tab with the job feedback
// banner below. The main window's File → Print… / Export… actions call print() / exportFile().
#pragma once

#include "Bridge.h"

#include <QWidget>

class KMessageWidget;
class QCheckBox;
class QComboBox;
class QPushButton;
class QSpinBox;
class QTabWidget;

namespace lumaprint {

class OutputPanel : public QWidget {
    Q_OBJECT
public:
    explicit OutputPanel(Bridge* bridge, QWidget* parent = nullptr);

public slots:
    /// Renders the sheet(s) and sends them to the selected CUPS printer (synchronous).
    void print();
    /// Asks for a file name and exports the 16-bit sheet(s).
    void exportFile();

private:
    void refresh();
    /// Runs an "output.*" operation and lets the views refresh.
    void op(const char* name, const QJsonObject& args);
    void showFeedback(const QJsonObject& result);

    Bridge* m_bridge;
    QTabWidget* m_tabs = nullptr;
    // Print tab.
    QComboBox* m_printScope = nullptr;
    QSpinBox* m_copies = nullptr;
    QCheckBox* m_testStrip = nullptr;
    QPushButton* m_printButton = nullptr;
    // Export tab.
    QComboBox* m_exportScope = nullptr;
    QComboBox* m_dpi = nullptr;
    QComboBox* m_colorSpace = nullptr;
    QComboBox* m_format = nullptr;
    QPushButton* m_exportButton = nullptr;
    KMessageWidget* m_feedback = nullptr;
    /// Last exported file (the next save dialog starts there, like egui's export path).
    QString m_lastExportPath;
    bool m_busy = false;
};

} // namespace lumaprint
