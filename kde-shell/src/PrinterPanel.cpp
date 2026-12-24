#include "PrinterPanel.h"

#include "Widgets.h"

#include <KColorScheme>

#include <QApplication>
#include <QCheckBox>
#include <QComboBox>
#include <QFormLayout>
#include <QGridLayout>
#include <QHBoxLayout>
#include <QIcon>
#include <QJsonArray>
#include <QLabel>
#include <QLayoutItem>
#include <QLineEdit>
#include <QProgressBar>
#include <QPushButton>
#include <QSignalBlocker>
#include <QToolButton>
#include <QVBoxLayout>
#include <QVariant>

namespace lumaprint {

namespace {

const QString kOptions = QStringLiteral("options");
const QString kCurrent = QStringLiteral("current");

/// A combo for long PPD labels that does not widen the dock.
QComboBox* makeCombo(QWidget* parent) {
    auto* combo = new QComboBox(parent);
    combo->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
    combo->setMinimumContentsLength(18);
    combo->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Fixed);
    combo->setMaxVisibleItems(24);
    return combo;
}

/// Fills a combo from a view-model choice `{options, current}`; the tooltip of the selected
/// option becomes the combo's tooltip.
void fillChoice(QComboBox* combo, const QJsonObject& choice) {
    // The panel refreshes on every model change: refill only when the choice changed.
    const QVariant last = combo->property("lpChoice");
    if (last.isValid() && last.toJsonObject() == choice) {
        return;
    }
    combo->setProperty("lpChoice", choice);
    const QJsonArray options = choice.value(kOptions).toArray();
    fillCombo(combo, options, choice.value(kCurrent).toString());
    // Custom media are marked with a star icon (egui: "★" prefix). fillCombo adds one combo
    // item per option, separators included, so the indexes match.
    const QIcon star = QIcon::fromTheme(QStringLiteral("rating"));
    for (int i = 0; i < options.size() && i < combo->count(); ++i) {
        if (options.at(i).toObject().value(QStringLiteral("custom")).toBool()) {
            combo->setItemIcon(i, star);
        }
    }
    combo->setToolTip(combo->currentData(Qt::ToolTipRole).toString());
}

} // namespace

PrinterPanel::PrinterPanel(Bridge* bridge, QWidget* parent) : QWidget(parent), m_bridge(bridge) {
    auto* layout = new QVBoxLayout(this);
    layout->addWidget(buildPresets());
    layout->addWidget(buildPrinter());
    layout->addWidget(buildStatus());
    layout->addStretch(1);

    connect(m_bridge, &Bridge::changed, this, &PrinterPanel::refresh);
    refresh();
}

bool PrinterPanel::op(const char* name, const QJsonObject& args) {
    const QByteArray full = QByteArray("printer.") + name;
    const QJsonObject answer = m_bridge->queryObject(full.constData(), args);
    m_bridge->notifyIfChanged();
    return answer.value(QStringLiteral("ok")).toBool();
}

// ------------------------------------------------------------------------ presets

QWidget* PrinterPanel::buildPresets() {
    auto* section = new Section(T("Presets"), this, true);
    QWidget* box = section->body();
    auto* form = new QFormLayout(box);
    form->setContentsMargins(0, 0, 0, 0);

    auto* loadRow = new QHBoxLayout;
    m_presetCombo = makeCombo(box);
    connect(m_presetCombo, &QComboBox::activated, this, [this](int index) {
        const QString name = m_presetCombo->itemData(index).toString();
        if (!name.isEmpty()) {
            op("load_preset", {{QStringLiteral("name"), name}});
        }
    });
    m_presetDelete = new QToolButton(box);
    m_presetDelete->setIcon(QIcon::fromTheme(QStringLiteral("edit-delete")));
    m_presetDelete->setToolTip(T("Delete the selected preset"));
    connect(m_presetDelete, &QToolButton::clicked, this, [this] {
        const QString name = comboKey(m_presetCombo);
        if (!name.isEmpty()) {
            op("delete_preset", {{QStringLiteral("name"), name}});
        }
    });
    loadRow->addWidget(m_presetCombo, 1);
    loadRow->addWidget(m_presetDelete);
    form->addRow(T("Load preset:"), loadRow);

    auto* saveRow = new QHBoxLayout;
    m_presetName = new QLineEdit(box);
    m_presetName->setPlaceholderText(T("Preset name"));
    m_presetName->setClearButtonEnabled(true);
    m_presetSave = new QPushButton(QIcon::fromTheme(QStringLiteral("document-save")), T("Save"), box);
    m_presetSave->setToolTip(T("Save printer, layout and color settings as a new preset"));
    m_presetSave->setEnabled(false);
    connect(m_presetName, &QLineEdit::textChanged, this,
            [this](const QString& text) { m_presetSave->setEnabled(!text.trimmed().isEmpty()); });
    connect(m_presetName, &QLineEdit::returnPressed, this, &PrinterPanel::savePreset);
    connect(m_presetSave, &QPushButton::clicked, this, &PrinterPanel::savePreset);
    saveRow->addWidget(m_presetName, 1);
    saveRow->addWidget(m_presetSave);
    form->addRow(T("Save as new:"), saveRow);
    return section;
}

void PrinterPanel::savePreset() {
    const QString name = m_presetName->text().trimmed();
    if (name.isEmpty()) {
        return;
    }
    if (op("save_preset", {{QStringLiteral("name"), name}})) {
        m_presetName->clear();
    }
}

void PrinterPanel::refreshPresets(const QJsonObject& vm) {
    fillChoice(m_presetCombo, vm.value(QStringLiteral("combo")).toObject());
    m_presetCombo->setEnabled(vm.value(QStringLiteral("has_presets")).toBool());
    m_presetDelete->setEnabled(!vm.value(QStringLiteral("active")).toString().isEmpty());
}

// ------------------------------------------------------------------------ printer

QWidget* PrinterPanel::buildPrinter() {
    auto* section = new Section(T("Printer"), this);
    QWidget* box = section->body();
    auto* outer = new QVBoxLayout(box);
    outer->setContentsMargins(0, 0, 0, 0);
    m_printerForm = new QFormLayout;
    outer->addLayout(m_printerForm);

    // Printer queue + reload
    auto* printerRow = new QHBoxLayout;
    m_printerCombo = makeCombo(box);
    connect(m_printerCombo, &QComboBox::activated, this, [this](int index) {
        const QString key = m_printerCombo->itemData(index).toString();
        if (!key.isEmpty()) {
            op("select_queue", {{QStringLiteral("key"), key}});
        }
    });
    auto* reload = new QToolButton(box);
    reload->setIcon(QIcon::fromTheme(QStringLiteral("view-refresh")));
    reload->setToolTip(T("Reload the installed system printers (CUPS)"));
    connect(reload, &QToolButton::clicked, this, [this] {
        QApplication::setOverrideCursor(Qt::WaitCursor);
        op("refresh_printers");
        QApplication::restoreOverrideCursor();
    });
    printerRow->addWidget(m_printerCombo, 1);
    printerRow->addWidget(reload);
    m_printerLabel = new QLabel(T("Printer:"), box);
    m_printerForm->addRow(m_printerLabel, printerRow);

    // Media type + MK/PK badge
    auto* mediaRow = new QHBoxLayout;
    m_mediaCombo = makeCombo(box);
    m_mediaCombo->setMaxVisibleItems(30);
    connect(m_mediaCombo, &QComboBox::activated, this, [this](int index) {
        const QString key = m_mediaCombo->itemData(index).toString();
        if (!key.isEmpty()) {
            op("set_media", {{QStringLiteral("key"), key}});
        }
    });
    m_inkBadge = new QLabel(box);
    QFont bold = m_inkBadge->font();
    bold.setBold(true);
    m_inkBadge->setFont(bold);
    mediaRow->addWidget(m_mediaCombo, 1);
    mediaRow->addWidget(m_inkBadge);
    m_printerForm->addRow(T("Media type:"), mediaRow);

    auto keyCombo = [this, box](const char* operation) {
        QComboBox* combo = makeCombo(box);
        connect(combo, &QComboBox::activated, this, [this, combo, operation](int index) {
            const QString key = combo->itemData(index).toString();
            if (!key.isEmpty()) {
                op(operation, {{QStringLiteral("key"), key}});
            }
        });
        return combo;
    };
    m_sizeCombo = keyCombo("set_paper_size");
    m_printerForm->addRow(T("Paper size:"), m_sizeCombo);
    m_sourceCombo = keyCombo("set_source");
    m_printerForm->addRow(T("Paper source:"), m_sourceCombo);

    m_borderless = new QCheckBox(T("Enable borderless printing"), box);
    connect(m_borderless, &QCheckBox::toggled, this,
            [this](bool on) { op("set_borderless", {{QStringLiteral("on"), on}}); });
    m_printerForm->addRow(T("Borderless:"), m_borderless);

    m_qualityCombo = keyCombo("set_quality");
    m_printerForm->addRow(T("Print quality:"), m_qualityCombo);

    m_customInfo = new QLabel(box);
    m_customInfo->setWordWrap(true);
    m_customInfo->setForegroundRole(QPalette::PlaceholderText);
    m_printerForm->addRow(T("Custom media:"), m_customInfo);

    // Detailed settings, collapsed like egui's collapsing header.
    m_detailedToggle = new QToolButton(box);
    m_detailedToggle->setText(T("Detailed settings"));
    m_detailedToggle->setCheckable(true);
    m_detailedToggle->setAutoRaise(true);
    m_detailedToggle->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
    m_detailedToggle->setArrowType(Qt::RightArrow);
    outer->addWidget(m_detailedToggle);

    m_detailedBox = new QWidget(box);
    auto* detailedLayout = new QVBoxLayout(m_detailedBox);
    detailedLayout->setContentsMargins(16, 0, 0, 0);
    const char* fields[] = {"black_enhance_overcoat", "gloss_smoothing", "bottom_edge_priority",
                            "apply_app_paper_settings"};
    for (const char* field : fields) {
        auto* check = new QCheckBox(m_detailedBox);
        const QString name = QString::fromLatin1(field);
        connect(check, &QCheckBox::toggled, this, [this, name](bool on) {
            op("set_detailed", {{QStringLiteral("field"), name}, {QStringLiteral("on"), on}});
        });
        m_detailed.insert(name, check);
        detailedLayout->addWidget(check);
    }
    m_detailedBox->setVisible(false);
    outer->addWidget(m_detailedBox);
    connect(m_detailedToggle, &QToolButton::toggled, this, [this](bool open) {
        m_detailedToggle->setArrowType(open ? Qt::DownArrow : Qt::RightArrow);
        m_detailedBox->setVisible(open);
    });
    return section;
}

void PrinterPanel::refreshPrinter(const QJsonObject& vm) {
    fillChoice(m_printerCombo, vm.value(QStringLiteral("printers")).toObject());
    m_printerLabel->setToolTip(vm.value(QStringLiteral("printer_tooltip")).toString());
    fillChoice(m_mediaCombo, vm.value(QStringLiteral("media")).toObject());

    m_inkBadge->setText(vm.value(QStringLiteral("ink_badge")).toString());
    m_inkBadge->setToolTip(vm.value(QStringLiteral("ink_badge_tooltip")).toString());
    const KColorScheme scheme(QPalette::Active, KColorScheme::Window);
    QPalette pal = m_inkBadge->palette();
    pal.setBrush(QPalette::WindowText,
                 scheme.foreground(vm.value(QStringLiteral("matte_black")).toBool()
                                       ? KColorScheme::NeutralText
                                       : KColorScheme::ActiveText));
    m_inkBadge->setPalette(pal);

    fillChoice(m_sizeCombo, vm.value(QStringLiteral("paper_size")).toObject());
    fillChoice(m_sourceCombo, vm.value(QStringLiteral("paper_source")).toObject());
    {
        const QSignalBlocker block(m_borderless);
        m_borderless->setChecked(vm.value(QStringLiteral("borderless")).toBool());
    }
    fillChoice(m_qualityCombo, vm.value(QStringLiteral("quality")).toObject());

    const QString info = vm.value(QStringLiteral("custom_media_info")).toString();
    m_customInfo->setText(info);
    m_printerForm->setRowVisible(m_customInfo, !info.isEmpty());

    for (const QJsonValue& v : vm.value(QStringLiteral("detailed")).toArray()) {
        const QJsonObject d = v.toObject();
        QCheckBox* check = m_detailed.value(d.value(QStringLiteral("field")).toString());
        if (check == nullptr) {
            continue;
        }
        const QSignalBlocker block(check);
        check->setText(d.value(QStringLiteral("label")).toString());
        check->setToolTip(d.value(QStringLiteral("tooltip")).toString());
        check->setChecked(d.value(QStringLiteral("checked")).toBool());
        check->setEnabled(d.value(QStringLiteral("enabled")).toBool());
    }
}

// ------------------------------------------------------------------------ status

QWidget* PrinterPanel::buildStatus() {
    auto* section = new Section(T("Printer status"), this);
    QWidget* box = section->body();
    auto* outer = new QVBoxLayout(box);
    outer->setContentsMargins(0, 0, 0, 0);

    auto* head = new QHBoxLayout;
    m_statusSummary = new QLabel(box);
    m_statusSummary->setWordWrap(true);
    auto* refresh = new QPushButton(QIcon::fromTheme(QStringLiteral("view-refresh")), T("Refresh"), box);
    refresh->setToolTip(T("Query status and ink levels of the selected printer via IPP"));
    connect(refresh, &QPushButton::clicked, this, [this] {
        QApplication::setOverrideCursor(Qt::WaitCursor);
        op("refresh_status");
        QApplication::restoreOverrideCursor();
    });
    head->addWidget(m_statusSummary, 1);
    head->addWidget(refresh, 0, Qt::AlignTop);
    outer->addLayout(head);

    m_inkEmpty = new QLabel(box);
    m_inkEmpty->setWordWrap(true);
    m_inkEmpty->setForegroundRole(QPalette::PlaceholderText);
    outer->addWidget(m_inkEmpty);

    m_inkBox = new QWidget(box);
    m_inkGrid = new QGridLayout(m_inkBox);
    m_inkGrid->setContentsMargins(0, 0, 0, 0);
    m_inkGrid->setColumnStretch(1, 1);
    outer->addWidget(m_inkBox);
    return section;
}

void PrinterPanel::refreshStatus(const QJsonObject& vm) {
    m_statusSummary->setText(vm.value(QStringLiteral("summary")).toString());
    m_statusSummary->setToolTip(vm.value(QStringLiteral("uri")).toString());

    const QJsonArray channels = vm.value(QStringLiteral("channels")).toArray();
    m_inkEmpty->setText(vm.value(QStringLiteral("empty_text")).toString());
    m_inkEmpty->setVisible(channels.isEmpty());
    m_inkBox->setVisible(!channels.isEmpty());

    QStringList codes;
    for (const QJsonValue& v : channels) {
        codes << v.toObject().value(QStringLiteral("code")).toString();
    }
    // Rebuild the rows only when the channel set changed; otherwise update the values.
    if (codes != m_inkCodes) {
        while (QLayoutItem* item = m_inkGrid->takeAt(0)) {
            delete item->widget();
            delete item;
        }
        for (int row = 0; row < channels.size(); ++row) {
            auto* code = new QLabel(m_inkBox);
            QFont bold = code->font();
            bold.setBold(true);
            code->setFont(bold);
            auto* bar = new QProgressBar(m_inkBox);
            bar->setRange(0, 100);
            bar->setTextVisible(true);
            bar->setFormat(QStringLiteral("%p%"));
            m_inkGrid->addWidget(code, row, 0);
            m_inkGrid->addWidget(bar, row, 1);
        }
        m_inkCodes = codes;
    }
    for (int row = 0; row < channels.size(); ++row) {
        const QJsonObject ch = channels.at(row).toObject();
        auto* codeItem = m_inkGrid->itemAtPosition(row, 0);
        auto* barItem = m_inkGrid->itemAtPosition(row, 1);
        auto* code = codeItem != nullptr ? qobject_cast<QLabel*>(codeItem->widget()) : nullptr;
        auto* bar = barItem != nullptr ? qobject_cast<QProgressBar*>(barItem->widget()) : nullptr;
        if (code == nullptr || bar == nullptr) {
            continue;
        }
        const QString name = ch.value(QStringLiteral("name")).toString();
        code->setText(ch.value(QStringLiteral("code")).toString());
        code->setToolTip(name);
        bar->setValue(ch.value(QStringLiteral("level")).toInt());
        bar->setToolTip(name);
        QPalette pal = bar->palette();
        pal.setColor(QPalette::Highlight, colorFromJson(ch.value(QStringLiteral("color"))));
        bar->setPalette(pal);
    }
}

// ------------------------------------------------------------------------ refresh

void PrinterPanel::refresh() {
    const QJsonObject vm = m_bridge->queryObject("printer_panel");
    refreshPresets(vm.value(QStringLiteral("presets")).toObject());
    refreshPrinter(vm.value(QStringLiteral("printer")).toObject());
    refreshStatus(vm.value(QStringLiteral("status")).toObject());
}

} // namespace lumaprint
