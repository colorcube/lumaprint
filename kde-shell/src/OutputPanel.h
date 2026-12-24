// Print and export (egui sticky footer): two pages, each shown in a dock of its own (Print,
// Export) with its job feedback banner. The main window's File → Print… / Export… actions call
// print() / exportFile().
#pragma once

#include "Bridge.h"

#include <QObject>

class KMessageWidget;
class QCheckBox;
class QComboBox;
class QPushButton;
class QSpinBox;
class QWidget;

namespace lumaprint {

class OutputPanel : public QObject {
    Q_OBJECT
public:
    /// The pages are created as children of `parent` and put into docks by the main window.
    explicit OutputPanel(Bridge* bridge, QWidget* parent);

    QWidget* printPage() const { return m_printPage; }
    QWidget* exportPage() const { return m_exportPage; }

public slots:
    /// Renders the sheet(s) and sends them to the selected CUPS printer (synchronous).
    void print();
    /// Asks for a file name and exports the 16-bit sheet(s).
    void exportFile();

private:
    void refresh();
    /// Runs an "output.*" operation and lets the views refresh.
    void op(const char* name, const QJsonObject& args);
    void showFeedback(KMessageWidget* banner, const QJsonObject& result);

    Bridge* m_bridge;
    QWidget* m_printPage = nullptr;
    QWidget* m_exportPage = nullptr;
    // Print page.
    QComboBox* m_printScope = nullptr;
    QSpinBox* m_copies = nullptr;
    QCheckBox* m_testStrip = nullptr;
    QPushButton* m_printButton = nullptr;
    // Export page.
    QComboBox* m_exportScope = nullptr;
    QComboBox* m_dpi = nullptr;
    QComboBox* m_colorSpace = nullptr;
    QComboBox* m_format = nullptr;
    QPushButton* m_exportButton = nullptr;
    KMessageWidget* m_printFeedback = nullptr;
    KMessageWidget* m_exportFeedback = nullptr;
    /// Last exported file (the next save dialog starts there, like egui's export path).
    QString m_lastExportPath;
    bool m_busy = false;
};

} // namespace lumaprint
