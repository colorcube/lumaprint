#include "OutputPanel.h"

#include "Widgets.h"

#include <KMessageWidget>

#include <QApplication>
#include <QCheckBox>
#include <QComboBox>
#include <QCoreApplication>
#include <QDir>
#include <QFileDialog>
#include <QFileInfo>
#include <QFormLayout>
#include <QIcon>
#include <QPushButton>
#include <QSignalBlocker>
#include <QSpinBox>
#include <QStandardPaths>
#include <QTabWidget>
#include <QVBoxLayout>

namespace lumaprint {

namespace {

QComboBox* makeCombo(QWidget* parent) {
    auto* combo = new QComboBox(parent);
    combo->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
    combo->setMinimumContentsLength(14);
    return combo;
}

QFormLayout* makeForm(QWidget* page) {
    auto* form = new QFormLayout(page);
    form->setFieldGrowthPolicy(QFormLayout::AllNonFixedFieldsGrow);
    return form;
}

} // namespace

OutputPanel::OutputPanel(Bridge* bridge, QWidget* parent) : QWidget(parent), m_bridge(bridge) {
    auto* root = new QVBoxLayout(this);
    root->setContentsMargins(0, 0, 0, 0);

    m_tabs = new QTabWidget(this);
    m_tabs->setDocumentMode(true);

    // --- Print tab ----------------------------------------------------------------------------
    auto* printPage = new QWidget(m_tabs);
    auto* printForm = makeForm(printPage);
    m_printScope = makeCombo(printPage);
    printForm->addRow(T("Range:"), m_printScope);

    m_copies = new QSpinBox(printPage);
    m_copies->setRange(1, 99);
    m_copies->setKeyboardTracking(false);
    m_copies->setToolTip(T("Number of copies of each sheet"));
    printForm->addRow(T("Copies:"), m_copies);

    m_testStrip = new QCheckBox(T("Print a 1:1 section"), printPage);
    m_testStrip->setToolTip(T("Prints only a narrow strip at 1:1 original scale to save paper"));
    printForm->addRow(T("Test strip:"), m_testStrip);

    m_printButton = new QPushButton(QIcon::fromTheme(QStringLiteral("document-print")), T("Print"), printPage);
    m_printButton->setToolTip(T("Send the job to the selected CUPS printer"));
    m_printButton->setMinimumHeight(m_printButton->sizeHint().height() + 6);
    printForm->addRow(m_printButton);
    m_tabs->addTab(printPage, QIcon::fromTheme(QStringLiteral("document-print")), T("Print"));

    // --- Export tab ---------------------------------------------------------------------------
    auto* exportPage = new QWidget(m_tabs);
    auto* exportForm = makeForm(exportPage);
    m_exportScope = makeCombo(exportPage);
    exportForm->addRow(T("Range:"), m_exportScope);
    m_dpi = makeCombo(exportPage);
    exportForm->addRow(T("Resolution:"), m_dpi);
    m_colorSpace = makeCombo(exportPage);
    exportForm->addRow(T("Color space:"), m_colorSpace);
    m_format = makeCombo(exportPage);
    exportForm->addRow(T("File format:"), m_format);

    m_exportButton = new QPushButton(QIcon::fromTheme(QStringLiteral("document-export")), QString(), exportPage);
    m_exportButton->setToolTip(T("Export the 16-bit sheet to a file"));
    m_exportButton->setMinimumHeight(m_exportButton->sizeHint().height() + 6);
    exportForm->addRow(m_exportButton);
    m_tabs->addTab(exportPage, QIcon::fromTheme(QStringLiteral("document-export")), T("Export"));

    root->addWidget(m_tabs);

    // --- Job feedback (both tabs) -------------------------------------------------------------
    m_feedback = new KMessageWidget(this);
    m_feedback->setWordWrap(true);
    m_feedback->setCloseButtonVisible(true);
    m_feedback->setVisible(false);
    root->addWidget(m_feedback);

    // --- Signals ------------------------------------------------------------------------------
    auto onScope = [this](QComboBox* combo) {
        op("output.set_scope", QJsonObject{{QStringLiteral("scope"), comboKey(combo)}});
    };
    connect(m_printScope, &QComboBox::activated, this, [this, onScope] { onScope(m_printScope); });
    connect(m_exportScope, &QComboBox::activated, this, [this, onScope] { onScope(m_exportScope); });
    connect(m_copies, &QSpinBox::valueChanged, this,
            [this](int v) { op("output.set_copies", QJsonObject{{QStringLiteral("copies"), v}}); });
    connect(m_testStrip, &QCheckBox::toggled, this,
            [this](bool on) { op("output.set_test_strip", QJsonObject{{QStringLiteral("enabled"), on}}); });
    connect(m_dpi, &QComboBox::activated, this,
            [this] { op("output.set_export", QJsonObject{{QStringLiteral("dpi"), comboKey(m_dpi)}}); });
    connect(m_colorSpace, &QComboBox::activated, this, [this] {
        op("output.set_export", QJsonObject{{QStringLiteral("color_space"), comboKey(m_colorSpace)}});
    });
    connect(m_format, &QComboBox::activated, this,
            [this] { op("output.set_export", QJsonObject{{QStringLiteral("format"), comboKey(m_format)}}); });
    connect(m_printButton, &QPushButton::clicked, this, &OutputPanel::print);
    connect(m_exportButton, &QPushButton::clicked, this, &OutputPanel::exportFile);

    connect(m_bridge, &Bridge::changed, this, &OutputPanel::refresh);
    refresh();
}

void OutputPanel::op(const char* name, const QJsonObject& args) {
    m_bridge->query(name, args);
    m_bridge->notifyIfChanged();
}

void OutputPanel::refresh() {
    const QJsonObject p = m_bridge->queryObject("output_panel");
    if (p.isEmpty()) {
        return;
    }
    const QString scope = p.value(QStringLiteral("scope")).toString();
    const QJsonArray scopes = p.value(QStringLiteral("scope_options")).toArray();
    fillCombo(m_printScope, scopes, scope);
    fillCombo(m_exportScope, scopes, scope);

    {
        const QSignalBlocker block(m_copies);
        m_copies->setRange(p.value(QStringLiteral("copies_min")).toInt(1), p.value(QStringLiteral("copies_max")).toInt(99));
        m_copies->setValue(p.value(QStringLiteral("copies")).toInt(1));
    }
    {
        const QSignalBlocker block(m_testStrip);
        m_testStrip->setChecked(p.value(QStringLiteral("test_strip")).toBool());
    }

    fillCombo(m_dpi, p.value(QStringLiteral("dpi_options")).toArray(), p.value(QStringLiteral("dpi")).toString());
    fillCombo(m_colorSpace, p.value(QStringLiteral("color_space_options")).toArray(),
              p.value(QStringLiteral("color_space")).toString());
    fillCombo(m_format, p.value(QStringLiteral("format_options")).toArray(), p.value(QStringLiteral("format")).toString());
    m_exportButton->setText(p.value(QStringLiteral("export_button")).toString());
}

void OutputPanel::showFeedback(const QJsonObject& result) {
    const bool ok = result.value(QStringLiteral("ok")).toBool();
    QString message = result.value(QStringLiteral("message")).toString();
    if (message.isEmpty() && !ok) {
        message = Tf("Print error: {error}", {{"error", QStringLiteral("?")}});
    }
    m_feedback->setMessageType(ok ? KMessageWidget::Positive : KMessageWidget::Error);
    m_feedback->setIcon(QIcon::fromTheme(ok ? QStringLiteral("dialog-positive") : QStringLiteral("dialog-error")));
    m_feedback->setText(message);
    m_feedback->setCloseButtonVisible(true);
    m_feedback->setVisible(true);
}

void OutputPanel::print() {
    if (m_busy) {
        return;
    }
    m_busy = true;
    m_tabs->setCurrentIndex(0);
    m_printButton->setEnabled(false);
    m_printButton->setText(T("Sending print job…"));
    m_feedback->setMessageType(KMessageWidget::Information);
    m_feedback->setIcon(QIcon::fromTheme(QStringLiteral("document-print")));
    m_feedback->setText(T("Rendering the sheet at 720 DPI and sending it to CUPS…"));
    m_feedback->setCloseButtonVisible(false);
    m_feedback->setVisible(true);
    QApplication::setOverrideCursor(Qt::WaitCursor);
    QCoreApplication::processEvents();

    const QJsonObject result = m_bridge->queryObject("print");

    QApplication::restoreOverrideCursor();
    m_printButton->setText(T("Print"));
    m_printButton->setEnabled(true);
    m_busy = false;
    showFeedback(result);
    m_bridge->notifyIfChanged();
}

void OutputPanel::exportFile() {
    if (m_busy) {
        return;
    }
    const QJsonObject p = m_bridge->queryObject("output_panel");
    const QString ext = p.value(QStringLiteral("extension")).toString(QStringLiteral("tif"));
    QStringList filters;
    for (const QJsonValue& f : p.value(QStringLiteral("file_filters")).toArray()) {
        filters << f.toString();
    }
    filters << T("All files") + QStringLiteral(" (*)");

    QString start;
    if (!m_lastExportPath.isEmpty()) {
        const QFileInfo last(m_lastExportPath);
        start = last.dir().filePath(last.completeBaseName() + QLatin1Char('.') + ext);
    } else {
        QString dir = QStandardPaths::writableLocation(QStandardPaths::PicturesLocation);
        if (dir.isEmpty()) {
            dir = QDir::homePath();
        }
        start = QDir(dir).filePath(p.value(QStringLiteral("default_file_name")).toString(QStringLiteral("lumaprint_sheet.tif")));
    }

    const QString path = QFileDialog::getSaveFileName(this, T("Export 16-bit sheet"), start, filters.join(QStringLiteral(";;")));
    if (path.isEmpty()) {
        return;
    }
    m_lastExportPath = path;

    m_busy = true;
    m_tabs->setCurrentIndex(1);
    m_exportButton->setEnabled(false);
    QApplication::setOverrideCursor(Qt::WaitCursor);
    QCoreApplication::processEvents();

    const QJsonObject result = m_bridge->queryObject("export", QJsonObject{{QStringLiteral("path"), path}});

    QApplication::restoreOverrideCursor();
    m_exportButton->setEnabled(true);
    m_busy = false;
    showFeedback(result);
    m_bridge->notifyIfChanged();
}

} // namespace lumaprint
