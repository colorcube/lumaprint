#include "OutputPanel.h"

#include "Widgets.h"

#include <KMessageWidget>

#include <QCheckBox>
#include <QComboBox>
#include <QDir>
#include <QFileDialog>
#include <QFileInfo>
#include <QFormLayout>
#include <QHBoxLayout>
#include <QIcon>
#include <QProgressBar>
#include <QPushButton>
#include <QSignalBlocker>
#include <QSpinBox>
#include <QStandardPaths>
#include <QToolButton>
#include <QDockWidget>
#include <QVBoxLayout>

#include <cmath>

namespace lumaprint {

namespace {

QComboBox* makeCombo(QWidget* parent) {
    auto* combo = new QComboBox(parent);
    combo->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
    combo->setMinimumContentsLength(14);
    return combo;
}

QFormLayout* makeForm(QWidget* page) {
    auto* form = page ? new QFormLayout(page) : new QFormLayout;
    form->setFieldGrowthPolicy(QFormLayout::AllNonFixedFieldsGrow);
    return form;
}

/// A hidden row with a progress bar and a cancel button for a running job.
QWidget* makeProgress(QWidget* page, QProgressBar** bar, QToolButton** cancel) {
    auto* row = new QWidget(page);
    auto* h = new QHBoxLayout(row);
    h->setContentsMargins(0, 0, 0, 0);
    *bar = new QProgressBar(row);
    (*bar)->setRange(0, 1000);
    (*bar)->setTextVisible(true);
    *cancel = new QToolButton(row);
    (*cancel)->setIcon(QIcon::fromTheme(QStringLiteral("process-stop")));
    (*cancel)->setToolTip(T("Cancel"));
    h->addWidget(*bar, 1);
    h->addWidget(*cancel);
    row->setVisible(false);
    return row;
}

KMessageWidget* makeFeedback(QWidget* page) {
    auto* banner = new KMessageWidget(page);
    banner->setWordWrap(true);
    banner->setCloseButtonVisible(true);
    banner->setVisible(false);
    return banner;
}

/// Brings the dock that shows `page` to the front (it may be a tab behind another dock).
void raiseDockOf(QWidget* page) {
    for (QWidget* w = page; w; w = w->parentWidget()) {
        if (auto* dock = qobject_cast<QDockWidget*>(w)) {
            dock->show();
            dock->raise();
            return;
        }
    }
}

} // namespace

OutputPanel::OutputPanel(Bridge* bridge, QWidget* parent) : QObject(parent), m_bridge(bridge) {
    // --- Print page ---------------------------------------------------------------------------
    m_printPage = new QWidget(parent);
    auto* printRoot = new QVBoxLayout(m_printPage);
    auto* printForm = makeForm(nullptr);
    printRoot->addLayout(printForm);
    m_printScope = makeCombo(m_printPage);
    printForm->addRow(T("Range:"), m_printScope);

    m_copies = new QSpinBox(m_printPage);
    m_copies->setRange(1, 99);
    m_copies->setKeyboardTracking(false);
    m_copies->setToolTip(T("Number of copies of each sheet"));
    printForm->addRow(T("Copies:"), m_copies);

    m_testStrip = new QCheckBox(T("Print a 1:1 section"), m_printPage);
    m_testStrip->setToolTip(T("Prints only a narrow strip at 1:1 original scale to save paper"));
    printForm->addRow(T("Test strip:"), m_testStrip);

    m_printButton = new QPushButton(QIcon::fromTheme(QStringLiteral("document-print")), T("Print"), m_printPage);
    m_printButton->setToolTip(T("Send the job to the selected CUPS printer"));
    m_printButton->setMinimumHeight(m_printButton->sizeHint().height() + 6);
    printForm->addRow(m_printButton);
    m_printProgress = makeProgress(m_printPage, &m_printBar, &m_printCancel);
    printRoot->addWidget(m_printProgress);
    m_printFeedback = makeFeedback(m_printPage);
    printRoot->addWidget(m_printFeedback);
    printRoot->addStretch(1);

    // --- Export page --------------------------------------------------------------------------
    m_exportPage = new QWidget(parent);
    auto* exportRoot = new QVBoxLayout(m_exportPage);
    auto* exportForm = makeForm(nullptr);
    exportRoot->addLayout(exportForm);
    m_exportScope = makeCombo(m_exportPage);
    exportForm->addRow(T("Range:"), m_exportScope);
    m_dpi = makeCombo(m_exportPage);
    exportForm->addRow(T("Resolution:"), m_dpi);
    m_colorSpace = makeCombo(m_exportPage);
    exportForm->addRow(T("Color space:"), m_colorSpace);
    m_format = makeCombo(m_exportPage);
    exportForm->addRow(T("File format:"), m_format);

    m_exportButton = new QPushButton(QIcon::fromTheme(QStringLiteral("document-export")), QString(), m_exportPage);
    m_exportButton->setToolTip(T("Export the 16-bit sheet to a file"));
    m_exportButton->setMinimumHeight(m_exportButton->sizeHint().height() + 6);
    exportForm->addRow(m_exportButton);
    m_exportProgress = makeProgress(m_exportPage, &m_exportBar, &m_exportCancel);
    exportRoot->addWidget(m_exportProgress);
    m_exportFeedback = makeFeedback(m_exportPage);
    exportRoot->addWidget(m_exportFeedback);
    exportRoot->addStretch(1);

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
    connect(m_printCancel, &QToolButton::clicked, this, [this] {
        if (m_printJob != 0) {
            m_bridge->cancelJob(m_printJob);
        }
    });
    connect(m_exportCancel, &QToolButton::clicked, this, [this] {
        if (m_exportJob != 0) {
            m_bridge->cancelJob(m_exportJob);
        }
    });
    connect(m_bridge, &Bridge::jobProgress, this, &OutputPanel::jobProgress);
    connect(m_bridge, &Bridge::jobFinished, this, &OutputPanel::jobFinished);

    connect(m_bridge, &Bridge::changed, this, &OutputPanel::refresh);
    refresh();
}

void OutputPanel::op(const char* name, const QJsonObject& args) {
    m_bridge->op(name, args);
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

void OutputPanel::showFeedback(KMessageWidget* banner, const QJsonObject& result) {
    const bool ok = result.value(QStringLiteral("ok")).toBool();
    QString message = result.value(QStringLiteral("message")).toString();
    if (message.isEmpty() && !ok) {
        message = Tf("Print error: {error}", {{"error", QStringLiteral("?")}});
    }
    banner->setMessageType(ok ? KMessageWidget::Positive : KMessageWidget::Error);
    banner->setIcon(QIcon::fromTheme(ok ? QStringLiteral("dialog-positive") : QStringLiteral("dialog-error")));
    banner->setText(message);
    banner->setCloseButtonVisible(true);
    banner->setVisible(true);
}

void OutputPanel::print() {
    raiseDockOf(m_printPage);
    if (outputRunning()) {
        return;
    }
    // Renders and spools on a thread in the core; the window stays usable meanwhile.
    const QJsonObject started = m_bridge->startJob("job.print");
    if (!started.value(QStringLiteral("ok")).toBool()) {
        showFeedback(m_printFeedback, started);
        return;
    }
    m_printJob = static_cast<quint64>(started.value(QStringLiteral("id")).toDouble());
    m_printFeedback->setVisible(false);
    showRunning(m_printProgress, m_printBar, T("Preparing…"));
    updateButtons();
}

void OutputPanel::exportFile() {
    if (outputRunning()) {
        raiseDockOf(m_exportPage);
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

    const QString path = QFileDialog::getSaveFileName(m_exportPage, T("Export 16-bit sheet"), start, filters.join(QStringLiteral(";;")));
    if (path.isEmpty()) {
        return;
    }
    m_lastExportPath = path;

    raiseDockOf(m_exportPage);
    const QJsonObject started = m_bridge->startJob("job.export", QJsonObject{{QStringLiteral("path"), path}});
    if (!started.value(QStringLiteral("ok")).toBool()) {
        showFeedback(m_exportFeedback, started);
        return;
    }
    m_exportJob = static_cast<quint64>(started.value(QStringLiteral("id")).toDouble());
    m_exportFeedback->setVisible(false);
    showRunning(m_exportProgress, m_exportBar, T("Preparing…"));
    updateButtons();
}

bool OutputPanel::outputRunning() const {
    return m_printJob != 0 || m_exportJob != 0;
}

void OutputPanel::updateButtons() {
    // One print or export at a time (each needs a full sheet in 16 bit and all cores).
    m_printButton->setEnabled(!outputRunning());
    m_exportButton->setEnabled(!outputRunning());
}

void OutputPanel::showRunning(QWidget* row, QProgressBar* bar, const QString& text) {
    bar->setValue(0);
    bar->setFormat(text);
    row->setVisible(true);
}

void OutputPanel::jobProgress(const QJsonObject& status) {
    const quint64 id = static_cast<quint64>(status.value(QStringLiteral("id")).toDouble());
    QProgressBar* bar = id == m_printJob ? m_printBar : id == m_exportJob ? m_exportBar : nullptr;
    if (!bar || id == 0) {
        return;
    }
    bar->setValue(static_cast<int>(std::lround(status.value(QStringLiteral("fraction")).toDouble() * 1000.0)));
    QString text = status.value(QStringLiteral("text")).toString();
    if (status.value(QStringLiteral("cancelling")).toBool()) {
        text = T("Cancelling…");
    }
    bar->setFormat(text.isEmpty() ? T("Preparing…") : text);
}

void OutputPanel::jobFinished(const QJsonObject& status) {
    const quint64 id = static_cast<quint64>(status.value(QStringLiteral("id")).toDouble());
    if (id == 0 || (id != m_printJob && id != m_exportJob)) {
        return;
    }
    const bool print = id == m_printJob;
    (print ? m_printProgress : m_exportProgress)->setVisible(false);
    (print ? m_printJob : m_exportJob) = 0;
    showFeedback(print ? m_printFeedback : m_exportFeedback, status.value(QStringLiteral("feedback")).toObject());
    updateButtons();
}

} // namespace lumaprint
