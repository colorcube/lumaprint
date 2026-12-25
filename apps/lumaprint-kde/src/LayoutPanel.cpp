#include "LayoutPanel.h"

#include "LayoutIcons.h"

#include "Widgets.h"

#include <QAbstractButton>
#include <QButtonGroup>
#include <QCheckBox>
#include <QComboBox>
#include <QFormLayout>
#include <QHBoxLayout>
#include <QJsonArray>
#include <QLabel>
#include <QPainter>
#include <QPixmap>
#include <QPushButton>
#include <QRadioButton>
#include <QSignalBlocker>
#include <QScopedValueRollback>
#include <QStackedWidget>
#include <QStandardItemModel>
#include <QToolButton>
#include <QVBoxLayout>

namespace lumaprint {

namespace {

// Order of the layout type buttons and of the pages in the stacked widget.
const char* const kTypeKeys[] = {"standard", "template", "gallery", "panorama", "gang"};
const LayoutIconKind kTypeIcons[] = {LayoutIconKind::Standard, LayoutIconKind::Template,
                                     LayoutIconKind::GalleryWrap, LayoutIconKind::Panorama,
                                     LayoutIconKind::GangSheet};
constexpr int kTypeCount = 5;

// Centering modes (serde names of CenteringMode) with their button icons.
const char* const kCenteringKeys[] = {"Center", "Horizontal", "Vertical", "None"};
const char* const kCenteringIcons[] = {"snap-bounding-box-center", "align-horizontal-center",
                                       "align-vertical-center", "transform-move"};
constexpr int kCenteringCount = 4;

// Size criteria (serde names of SizingCriterion).
const char* const kCriterionKeys[] = {"Margin", "ImageSize", "Frame"};

QString str(const QJsonObject& o, const char* key) {
    return o.value(QLatin1String(key)).toString();
}

double num(const QJsonObject& o, const char* key) {
    return o.value(QLatin1String(key)).toDouble();
}

bool flag(const QJsonObject& o, const char* key) {
    return o.value(QLatin1String(key)).toBool();
}

QJsonObject obj(const QJsonObject& o, const char* key) {
    return o.value(QLatin1String(key)).toObject();
}

QIcon swatch(const QColor& color) {
    QPixmap pm(14, 14);
    pm.fill(color);
    QPainter p(&pm);
    p.setPen(QColor(120, 120, 120));
    p.drawRect(pm.rect().adjusted(0, 0, -1, -1));
    return QIcon(pm);
}

/// A row widget with `a × b` (two inputs separated by a multiplication sign).
QWidget* pairRow(QWidget* a, QWidget* b, const QString& sep = QStringLiteral("×")) {
    auto* row = new QWidget;
    auto* h = new QHBoxLayout(row);
    h->setContentsMargins(0, 0, 0, 0);
    h->addWidget(a, 1);
    h->addWidget(new QLabel(sep));
    h->addWidget(b, 1);
    return row;
}

QFormLayout* newForm(QWidget* page) {
    auto* form = new QFormLayout(page);
    form->setContentsMargins(0, 0, 0, 0);
    form->setFieldGrowthPolicy(QFormLayout::AllNonFixedFieldsGrow);
    return form;
}

QToolButton* checkableTool(const QString& text, const QString& icon = QString()) {
    auto* b = new QToolButton;
    b->setText(text);
    b->setCheckable(true);
    b->setAutoRaise(true);
    if (!icon.isEmpty()) {
        b->setIcon(QIcon::fromTheme(icon));
        b->setToolButtonStyle(Qt::ToolButtonTextUnderIcon);
    } else {
        b->setToolButtonStyle(Qt::ToolButtonTextOnly);
    }
    return b;
}

/// Selects the combo item with `key` (Qt::UserRole); shows `placeholder` when none matches.
void selectKey(QComboBox* combo, const QString& key, const QString& placeholder = QString()) {
    const QSignalBlocker block(combo);
    combo->setPlaceholderText(placeholder);
    combo->setCurrentIndex(key.isEmpty() ? -1 : combo->findData(key));
}

void setChecked(QAbstractButton* b, bool on) {
    const QSignalBlocker block(b);
    b->setChecked(on);
}

} // namespace

LayoutPanel::LayoutPanel(Bridge* bridge, QWidget* parent) : QWidget(parent), m_bridge(bridge) {
    auto* root = new QVBoxLayout(this);

    // Layout type: caption, a row of type buttons and "apply to all sheets".
    auto* typeCaption = new QHBoxLayout;
    typeCaption->addWidget(new QLabel(T("Layout type:")));
    m_kindLabel = new QLabel;
    QFont bold = m_kindLabel->font();
    bold.setBold(true);
    m_kindLabel->setFont(bold);
    m_kindLabel->setWordWrap(true);
    typeCaption->addWidget(m_kindLabel, 1);
    root->addLayout(typeCaption);

    auto* typeRow = new QHBoxLayout;
    typeRow->setSpacing(2);
    m_typeGroup = new QButtonGroup(this);
    m_typeGroup->setExclusive(true);
    for (int i = 0; i < kTypeCount; ++i) {
        auto* b = checkableTool(QString());
        b->setIcon(layoutTypeIcon(kTypeIcons[i]));
        b->setToolButtonStyle(Qt::ToolButtonTextUnderIcon);
        b->setIconSize(QSize(36, 27));
        b->setSizePolicy(QSizePolicy::Expanding, QSizePolicy::Preferred);
        m_typeGroup->addButton(b, i);
        typeRow->addWidget(b);
    }
    connect(m_typeGroup, &QButtonGroup::idClicked, this, [this](int id) {
        if (id >= 0 && id < kTypeCount) {
            op("set_type", QJsonObject{{QStringLiteral("kind"), QString::fromLatin1(kTypeKeys[id])}});
        }
    });
    root->addLayout(typeRow);

    m_applyAll = new QPushButton(QIcon::fromTheme(QStringLiteral("edit-paste-style")), QString());
    m_applyAll->setToolTip(T("Applies the current sheet's layout to all other sheets in the print job"));
    connect(m_applyAll, &QPushButton::clicked, this, [this] { op("apply_all"); });
    root->addWidget(m_applyAll);

    m_stack = new QStackedWidget;
    m_stack->addWidget(buildStandard());
    m_stack->addWidget(buildTemplate());
    m_stack->addWidget(buildGallery());
    m_stack->addWidget(buildPanorama());
    m_stack->addWidget(buildGang());
    root->addWidget(m_stack);
    root->addStretch(1);

    connect(m_bridge, &Bridge::changed, this, &LayoutPanel::refresh);
    refresh();
}

// ------------------------------------------------------------------------------ helpers

void LayoutPanel::op(const char* name, const QJsonValue& args) {
    if (m_refreshing) {
        return;
    }
    const QByteArray full = QByteArray("layout.") + name;
    m_bridge->op(full.constData(), args);
}

void LayoutPanel::patch(const QJsonObject& partial) {
    op("patch", partial);
}

LengthSpin* LayoutPanel::lengthSpin(double minMm, double maxMm) {
    auto* spin = new LengthSpin;
    spin->setRangeMm(minMm, maxMm);
    return spin;
}

LayoutPanel::OrientationRow LayoutPanel::makeOrientationRow() {
    OrientationRow r;
    r.row = new QWidget;
    auto* h = new QHBoxLayout(r.row);
    h->setContentsMargins(0, 0, 0, 0);
    r.portrait = new QRadioButton(T("Portrait"));
    r.landscape = new QRadioButton(T("Landscape"));
    h->addWidget(r.portrait);
    h->addWidget(r.landscape);
    h->addStretch(1);
    connect(r.portrait, &QRadioButton::clicked, this,
            [this] { patch({{QStringLiteral("orientation"), QStringLiteral("Portrait")}}); });
    connect(r.landscape, &QRadioButton::clicked, this,
            [this] { patch({{QStringLiteral("orientation"), QStringLiteral("Landscape")}}); });
    return r;
}

void LayoutPanel::refreshOrientation(OrientationRow& row, const QJsonObject& spec) {
    const bool landscape = str(spec, "orientation") == QStringLiteral("Landscape");
    setChecked(row.portrait, !landscape);
    setChecked(row.landscape, landscape);
}

void LayoutPanel::addFrameLineRows(QFormLayout* form, FrameLineRows& rows) {
    rows.form = form;
    auto* lineRow = new QWidget;
    auto* h = new QHBoxLayout(lineRow);
    h->setContentsMargins(0, 0, 0, 0);
    rows.enabled = new QCheckBox(T("Active"));
    rows.width = lengthSpin(0.1, 5.0);
    rows.width->setPrefix(T("Width "));
    h->addWidget(rows.enabled);
    h->addWidget(rows.width, 1);
    form->addRow(T("Frame line:"), lineRow);
    connect(rows.enabled, &QCheckBox::clicked, this, [this](bool on) {
        patch({{QStringLiteral("frame_line"), QJsonObject{{QStringLiteral("enabled"), on}}}});
    });
    connect(rows.width, &LengthSpin::mmEdited, this, [this](double mm) {
        patch({{QStringLiteral("frame_line"), QJsonObject{{QStringLiteral("thickness_mm"), mm}}}});
    });

    rows.colorRow = new QWidget;
    auto* c = new QHBoxLayout(rows.colorRow);
    c->setContentsMargins(0, 0, 0, 0);
    rows.pick = new ColorButton;
    rows.pick->setToolTip(T("Pick a custom frame color"));
    rows.combo = new QComboBox;
    rows.combo->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
    rows.combo->setMinimumContentsLength(12);
    rows.add = new QToolButton;
    rows.add->setIcon(QIcon::fromTheme(QStringLiteral("list-add")));
    rows.add->setToolTip(T("Add the current custom color to the list"));
    rows.remove = new QToolButton;
    rows.remove->setIcon(QIcon::fromTheme(QStringLiteral("list-remove")));
    rows.remove->setToolTip(T("Remove this saved custom color from the list"));
    c->addWidget(rows.pick);
    c->addWidget(rows.combo, 1);
    c->addWidget(rows.add);
    c->addWidget(rows.remove);
    form->addRow(T("Frame color:"), rows.colorRow);
    connect(rows.pick, &ColorButton::colorPicked, this,
            [this](const QColor& color) { op("frame_color", QJsonObject{{QStringLiteral("color"), colorToJson(color)}}); });
    QComboBox* combo = rows.combo;
    connect(combo, &QComboBox::activated, this, [this, combo](int index) {
        const QString key = combo->itemData(index).toString();
        if (!key.isEmpty()) {
            op("frame_color", QJsonObject{{QStringLiteral("key"), key}});
        }
    });
    connect(rows.add, &QToolButton::clicked, this, [this] { op("add_frame_color"); });
    connect(rows.remove, &QToolButton::clicked, this, [this] { op("remove_frame_color"); });
}

void LayoutPanel::refreshFrameLine(FrameLineRows& rows, const QJsonObject& vm, const QJsonObject& spec) {
    Q_UNUSED(spec);
    const bool enabled = flag(vm, "enabled");
    setChecked(rows.enabled, enabled);
    const QSignalBlocker blockWidth(rows.width);
    rows.width->setUnit(m_unit);
    rows.width->setSingleStep(m_unit == QStringLiteral("Inch") ? 0.005 : 0.1);
    rows.width->setDecimals(m_unit == QStringLiteral("Inch") ? 3 : 1);
    rows.width->setMm(num(vm, "thickness_mm"));
    rows.width->setVisible(enabled);
    rows.form->setRowVisible(rows.colorRow, enabled);
    if (!enabled) {
        return;
    }
    rows.pick->setColor(colorFromJson(vm.value(QStringLiteral("color"))));

    // Colour combo: gray tones, then the saved custom colours, each group with a caption.
    const QSignalBlocker block(rows.combo);
    rows.combo->clear();
    auto* model = qobject_cast<QStandardItemModel*>(rows.combo->model());
    QString group;
    for (const QJsonValue& v : vm.value(QStringLiteral("options")).toArray()) {
        const QJsonObject o = v.toObject();
        const QString g = str(o, "group");
        if (g != group) {
            group = g;
            if (rows.combo->count() > 0) {
                rows.combo->insertSeparator(rows.combo->count());
            }
            rows.combo->addItem(g == QStringLiteral("gray") ? T("Gray tones:") : T("Custom colors:"));
            if (model) {
                if (QStandardItem* item = model->item(rows.combo->count() - 1)) {
                    item->setEnabled(false);
                    QFont f = item->font();
                    f.setBold(true);
                    item->setFont(f);
                }
            }
        }
        rows.combo->addItem(swatch(colorFromJson(o.value(QStringLiteral("color")))), str(o, "label"),
                            str(o, "key"));
    }
    selectKey(rows.combo, str(vm, "current"), str(vm, "custom_label"));
    rows.add->setVisible(!flag(vm, "can_remove"));
    rows.add->setEnabled(flag(vm, "can_add"));
    rows.remove->setVisible(flag(vm, "can_remove"));
}

// ------------------------------------------------------------------------------ pages

QWidget* LayoutPanel::buildStandard() {
    auto* page = new QWidget;
    auto* form = newForm(page);
    m_stdForm = form;

    m_stdOrientation = makeOrientationRow();
    form->addRow(T("Orientation:"), m_stdOrientation.row);

    m_stdBorderless = new QComboBox;
    fillCombo(m_stdBorderless,
              QJsonArray{QJsonObject{{QStringLiteral("key"), QStringLiteral("None")}, {QStringLiteral("label"), T("Off")}},
                         QJsonObject{{QStringLiteral("key"), QStringLiteral("Min")}, {QStringLiteral("label"), QStringLiteral("Min")}},
                         QJsonObject{{QStringLiteral("key"), QStringLiteral("Standard")}, {QStringLiteral("label"), QStringLiteral("Std")}},
                         QJsonObject{{QStringLiteral("key"), QStringLiteral("Max")}, {QStringLiteral("label"), QStringLiteral("Max")}}},
              QString());
    connect(m_stdBorderless, &QComboBox::activated, this, [this](int) {
        patch({{QStringLiteral("borderless_expand"), comboKey(m_stdBorderless)}});
    });
    form->addRow(T("Borderless expansion:"), m_stdBorderless);

    m_stdFitToPaper = new QCheckBox(T("Fit to paper"));
    connect(m_stdFitToPaper, &QCheckBox::clicked, this,
            [this](bool on) { patch({{QStringLiteral("fit_to_scale"), on}}); });
    form->addRow(T("Scaling:"), m_stdFitToPaper);

    // Centering: icon buttons Center / Horiz. / Vert. / Free.
    m_stdCenteringRow = new QWidget;
    auto* ch = new QHBoxLayout(m_stdCenteringRow);
    ch->setContentsMargins(0, 0, 0, 0);
    ch->setSpacing(2);
    m_stdCentering = new QButtonGroup(this);
    const QString centeringText[] = {T("Center"), QStringLiteral("Horiz."), QStringLiteral("Vert."), T("Free")};
    for (int i = 0; i < kCenteringCount; ++i) {
        auto* b = checkableTool(centeringText[i], QString::fromLatin1(kCenteringIcons[i]));
        m_stdCentering->addButton(b, i);
        ch->addWidget(b);
    }
    ch->addStretch(1);
    connect(m_stdCentering, &QButtonGroup::idClicked, this, [this](int id) {
        if (!m_refreshing && id >= 0 && id < kCenteringCount) {
            m_bridge->action("StdSetCentering", QJsonValue(QString::fromLatin1(kCenteringKeys[id])));
        }
    });
    form->addRow(T("Centering:"), m_stdCenteringRow);

    // Size criterion: Margins / Image size / Frame, plus the original size.
    m_stdCriterionRow = new QWidget;
    auto* crh = new QHBoxLayout(m_stdCriterionRow);
    crh->setContentsMargins(0, 0, 0, 0);
    crh->setSpacing(2);
    m_stdCriterion = new QButtonGroup(this);
    const QString criterionText[] = {T("Margins"), T("Image size"), T("Frame")};
    for (int i = 0; i < 3; ++i) {
        auto* b = checkableTool(criterionText[i]);
        m_stdCriterion->addButton(b, i);
        crh->addWidget(b);
    }
    if (QAbstractButton* frame = m_stdCriterion->button(2)) {
        frame->setToolTip(T("Fixed frame size: the frame stays exact while the image fits or fills inside (Shift+drag to pan)"));
    }
    connect(m_stdCriterion, &QButtonGroup::idClicked, this, [this](int id) {
        if (!m_refreshing && id >= 0 && id < 3) {
            m_bridge->action("StdSetCriterion", QJsonValue(QString::fromLatin1(kCriterionKeys[id])));
        }
    });
    m_stdOriginal = new QToolButton;
    m_stdOriginal->setText(QStringLiteral("Original"));
    m_stdOriginal->setIcon(QIcon::fromTheme(QStringLiteral("zoom-original")));
    m_stdOriginal->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
    connect(m_stdOriginal, &QToolButton::clicked, this,
            [this] { m_bridge->action(QJsonValue(QStringLiteral("StdOriginalSize"))); });
    crh->addStretch(1);
    crh->addWidget(m_stdOriginal);
    form->addRow(T("Size:"), m_stdCriterionRow);

    // Margins (criterion Margin).
    for (int edge = 0; edge < 4; ++edge) {
        m_stdMargin[edge] = lengthSpin(0.0, 800.0);
        connect(m_stdMargin[edge], &LengthSpin::mmEdited, this, [this, edge](double mm) {
            m_bridge->action("StdSetMargin",
                             QJsonObject{{QStringLiteral("edge"), edge}, {QStringLiteral("value_mm"), mm}});
        });
    }
    m_stdTopBottomRow = pairRow(m_stdMargin[0], m_stdMargin[1]);
    m_stdLeftRightRow = pairRow(m_stdMargin[2], m_stdMargin[3]);
    form->addRow(T("Top / bottom:"), m_stdTopBottomRow);
    form->addRow(T("Left / right:"), m_stdLeftRightRow);

    // Frame format preset (criterion Frame).
    m_stdFramePreset = new QComboBox;
    m_stdFramePreset->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
    m_stdFramePreset->setMinimumContentsLength(14);
    connect(m_stdFramePreset, &QComboBox::activated, this, [this](int) {
        op("std_frame_preset", QJsonObject{{QStringLiteral("key"), comboKey(m_stdFramePreset)}});
    });
    form->addRow(T("Format:"), m_stdFramePreset);

    // Image / frame size and position (criteria ImageSize and Frame).
    m_stdWidth = lengthSpin(10.0, 600.0);
    m_stdHeight = lengthSpin(10.0, 800.0);
    connect(m_stdWidth, &LengthSpin::mmEdited, this, [this](double mm) {
        m_bridge->action("StdSetSize", QJsonObject{{QStringLiteral("width_mm"), mm}});
    });
    connect(m_stdHeight, &LengthSpin::mmEdited, this, [this](double mm) {
        m_bridge->action("StdSetSize", QJsonObject{{QStringLiteral("height_mm"), mm}});
    });
    m_stdSizeRow = pairRow(m_stdWidth, m_stdHeight);
    form->addRow(T("Width / height:"), m_stdSizeRow);

    m_stdX = lengthSpin(0.0, 800.0);
    m_stdY = lengthSpin(0.0, 800.0);
    m_stdX->setToolTip(T("Distance from the left paper edge"));
    m_stdY->setToolTip(T("Distance from the top paper edge"));
    connect(m_stdX, &LengthSpin::mmEdited, this, [this](double mm) {
        patch({{QStringLiteral("manual_rect_mm"), QJsonObject{{QStringLiteral("x_mm"), mm}}}});
    });
    connect(m_stdY, &LengthSpin::mmEdited, this, [this](double mm) {
        patch({{QStringLiteral("manual_rect_mm"), QJsonObject{{QStringLiteral("y_mm"), mm}}}});
    });
    m_stdPositionRow = pairRow(m_stdX, m_stdY);
    form->addRow(T("Position (L / T):"), m_stdPositionRow);

    m_stdKeepAspect = new QCheckBox(T("Lock aspect ratio"));
    connect(m_stdKeepAspect, &QCheckBox::clicked, this, [this](bool on) {
        m_bridge->action("SetKeepAspect", QJsonObject{{QStringLiteral("page_index"), m_activePage},
                                                      {QStringLiteral("keep"), on}});
    });
    form->addRow(T("Proportions:"), m_stdKeepAspect);

    addFrameLineRows(form, m_stdFrame);
    return page;
}

QWidget* LayoutPanel::buildTemplate() {
    auto* page = new QWidget;
    auto* outer = new QVBoxLayout(page);
    outer->setContentsMargins(0, 0, 0, 0);
    auto* formHost = new QWidget;
    auto* form = newForm(formHost);
    outer->addWidget(formHost);

    m_tplCombo = new QComboBox;
    m_tplCombo->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
    m_tplCombo->setMinimumContentsLength(16);
    connect(m_tplCombo, &QComboBox::activated, this,
            [this](int) { op("template", QJsonObject{{QStringLiteral("id"), comboKey(m_tplCombo)}}); });
    form->addRow(T("Template:"), m_tplCombo);

    m_tplOrientation = makeOrientationRow();
    form->addRow(T("Orientation:"), m_tplOrientation.row);

    m_tplShowFull = new QCheckBox(T("Show entire images"));
    connect(m_tplShowFull, &QCheckBox::clicked, this,
            [this](bool on) { patch({{QStringLiteral("show_full_images"), on}}); });
    form->addRow(T("Fit:"), m_tplShowFull);

    m_tplCutMarks = new QCheckBox(T("Corner cut marks at slots"));
    connect(m_tplCutMarks, &QCheckBox::clicked, this,
            [this](bool on) { patch({{QStringLiteral("cut_marks"), on}}); });
    form->addRow(T("Cut marks:"), m_tplCutMarks);

    addFrameLineRows(form, m_tplFrame);

    m_tplCaption = new QComboBox;
    m_tplCaption->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
    m_tplCaption->setMinimumContentsLength(14);
    connect(m_tplCaption, &QComboBox::activated, this,
            [this](int) { patch({{QStringLiteral("caption_mode"), comboKey(m_tplCaption)}}); });
    form->addRow(T("Caption:"), m_tplCaption);

    auto* buttons = new QHBoxLayout;
    auto* studioNew = new QPushButton(QIcon::fromTheme(QStringLiteral("document-new-from-template")),
                                      T("Template studio (new…)"));
    studioNew->setToolTip(T("Opens the two-step template studio (1. grid & bento wizard -> 2. free slot "
                            "editor with millimeter input)"));
    auto* studioEdit = new QPushButton(QIcon::fromTheme(QStringLiteral("document-edit")), T("Edit current…"));
    studioEdit->setToolTip(T("Loads the selected template directly into the free millimeter slot editor of "
                             "the template studio"));
    connect(studioNew, &QPushButton::clicked, this, [this] { emit openTemplateStudio(false); });
    connect(studioEdit, &QPushButton::clicked, this, [this] { emit openTemplateStudio(true); });
    buttons->addWidget(studioNew);
    buttons->addWidget(studioEdit);
    buttons->addStretch(1);
    outer->addLayout(buttons);
    return page;
}

QWidget* LayoutPanel::buildGallery() {
    auto* page = new QWidget;
    auto* form = newForm(page);

    m_gwRequired = new QLabel;
    QFont bold = m_gwRequired->font();
    bold.setBold(true);
    m_gwRequired->setFont(bold);
    form->addRow(T("Required paper:"), m_gwRequired);

    m_gwWidth = lengthSpin(50.0, 500.0);
    m_gwHeight = lengthSpin(50.0, 700.0);
    connect(m_gwWidth, &LengthSpin::mmEdited, this, [this](double mm) {
        patch({{QStringLiteral("canvas_size_mm"), QJsonObject{{QStringLiteral("width_mm"), mm}}}});
    });
    connect(m_gwHeight, &LengthSpin::mmEdited, this, [this](double mm) {
        patch({{QStringLiteral("canvas_size_mm"), QJsonObject{{QStringLiteral("height_mm"), mm}}}});
    });
    form->addRow(T("Canvas (W × H):"), pairRow(m_gwWidth, m_gwHeight));

    m_gwDepth = lengthSpin(5.0, 60.0);
    m_gwBack = lengthSpin(0.0, 12.7);
    connect(m_gwDepth, &LengthSpin::mmEdited, this,
            [this](double mm) { patch({{QStringLiteral("thickness_mm"), mm}}); });
    connect(m_gwBack, &LengthSpin::mmEdited, this,
            [this](double mm) { patch({{QStringLiteral("back_extension_mm"), mm}}); });
    form->addRow(T("Stretcher depth:"), pairRow(m_gwDepth, m_gwBack, T("+ back:")));

    m_gwEffect = new QComboBox;
    connect(m_gwEffect, &QComboBox::activated, this,
            [this](int) { op("gallery_effect", QJsonObject{{QStringLiteral("key"), comboKey(m_gwEffect)}}); });
    form->addRow(T("Edge effect:"), m_gwEffect);

    m_gwCutMarks = new QCheckBox(T("Print corner fold marks"));
    connect(m_gwCutMarks, &QCheckBox::clicked, this,
            [this](bool on) { patch({{QStringLiteral("cut_marks"), on}}); });
    form->addRow(T("Cut marks:"), m_gwCutMarks);
    return page;
}

QWidget* LayoutPanel::buildPanorama() {
    auto* page = new QWidget;
    auto* form = newForm(page);
    m_panoWidth = lengthSpin(89.0, 431.8);
    connect(m_panoWidth, &LengthSpin::mmEdited, this,
            [this](double mm) { patch({{QStringLiteral("print_width_mm"), mm}}); });
    form->addRow(T("Roll width:"), m_panoWidth);
    return page;
}

QWidget* LayoutPanel::buildGang() {
    auto* page = new QWidget;
    auto* outer = new QVBoxLayout(page);
    outer->setContentsMargins(0, 0, 0, 0);
    auto* formHost = new QWidget;
    auto* form = newForm(formHost);
    outer->addWidget(formHost);

    m_gangOrientation = makeOrientationRow();
    form->addRow(T("Orientation:"), m_gangOrientation.row);

    m_gangMargin = lengthSpin(0.0, 50.0);
    m_gangMargin->setPrefix(T("Margin "));
    m_gangMargin->setToolTip(T("Minimum margin of the gang sheet"));
    m_gangGap = lengthSpin(0.0, 30.0);
    m_gangGap->setPrefix(T("Gap "));
    m_gangGap->setToolTip(T("Cutting gap between the nested images"));
    connect(m_gangMargin, &LengthSpin::mmEdited, this,
            [this](double mm) { patch({{QStringLiteral("page_margin_mm"), mm}}); });
    connect(m_gangGap, &LengthSpin::mmEdited, this,
            [this](double mm) { patch({{QStringLiteral("nest_gap_mm"), mm}}); });
    form->addRow(T("Margin / gap:"), pairRow(m_gangMargin, m_gangGap, QString()));

    m_gangRotate = new QCheckBox(T("Allow 90° rotation"));
    m_gangRotate->setToolTip(
        T("Automatically rotates images by 90° when needed to fit more photos onto the sheet"));
    connect(m_gangRotate, &QCheckBox::clicked, this,
            [this](bool on) { patch({{QStringLiteral("allow_rotation_in_nest"), on}}); });
    form->addRow(T("Auto nesting:"), m_gangRotate);

    m_gangCutMarks = new QCheckBox(T("Corner cut marks at images"));
    connect(m_gangCutMarks, &QCheckBox::clicked, this,
            [this](bool on) { patch({{QStringLiteral("cut_marks"), on}}); });
    form->addRow(T("Cut marks:"), m_gangCutMarks);

    addFrameLineRows(form, m_gangFrame);

    m_gangSizeLabel = new QLabel;
    m_gangPreset = new QComboBox;
    m_gangPreset->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
    m_gangPreset->setMinimumContentsLength(14);
    connect(m_gangPreset, &QComboBox::activated, this,
            [this](int) { op("gang_preset", QJsonObject{{QStringLiteral("key"), comboKey(m_gangPreset)}}); });
    form->addRow(m_gangSizeLabel, m_gangPreset);

    m_gangWidth = lengthSpin(10.0, 800.0);
    m_gangHeight = lengthSpin(10.0, 800.0);
    connect(m_gangWidth, &LengthSpin::mmEdited, this,
            [this](double mm) { op("gang_size", QJsonObject{{QStringLiteral("width_mm"), mm}}); });
    connect(m_gangHeight, &LengthSpin::mmEdited, this,
            [this](double mm) { op("gang_size", QJsonObject{{QStringLiteral("height_mm"), mm}}); });
    auto* sizeRow = pairRow(m_gangWidth, m_gangHeight);
    auto* swap = new QToolButton;
    swap->setIcon(QIcon::fromTheme(QStringLiteral("exchange-positions")));
    swap->setToolTip(T("Swap width and height"));
    connect(swap, &QToolButton::clicked, this,
            [this] { op("gang_size", QJsonObject{{QStringLiteral("swap"), true}}); });
    sizeRow->layout()->addWidget(swap);
    form->addRow(T("Width / height:"), sizeRow);

    m_gangKeepAspect = new QCheckBox(T("Lock aspect ratio"));
    connect(m_gangKeepAspect, &QCheckBox::clicked, this,
            [this](bool on) { patch({{QStringLiteral("keep_aspect_ratio"), on}}); });
    form->addRow(T("Proportions:"), m_gangKeepAspect);

    auto* buttons = new QHBoxLayout;
    auto* applySize = new QPushButton(QIcon::fromTheme(QStringLiteral("transform-scale")),
                                      T("Apply size to all images"));
    applySize->setToolTip(T("Applies the chosen image size to all placed images on the gang sheet"));
    connect(applySize, &QPushButton::clicked, this, [this] { op("gang_apply_all"); });
    m_gangPack = new QPushButton(QIcon::fromTheme(QStringLiteral("package")), T("Pack all"));
    m_gangPack->setToolTip(T("Packs all images from the image pool onto the gang sheet to save space"));
    connect(m_gangPack, &QPushButton::clicked, this, [this] { op("pack_all"); });
    buttons->addWidget(applySize);
    buttons->addWidget(m_gangPack);
    buttons->addStretch(1);
    outer->addLayout(buttons);
    return page;
}

// ------------------------------------------------------------------------------ refresh

void LayoutPanel::refresh() {
    const QJsonObject vm = m_bridge->queryObject("layout_panel");
    if (vm.isEmpty()) {
        return;
    }
    const QScopedValueRollback refreshing(m_refreshing, true);
    m_unit = str(vm, "unit");
    m_activePage = vm.value(QStringLiteral("active_page")).toInt();
    const QString kind = str(vm, "kind");
    const QJsonObject spec = obj(vm, "spec");

    m_kindLabel->setText(str(vm, "kind_label"));
    const QJsonArray types = vm.value(QStringLiteral("types")).toArray();
    int page = 0;
    for (int i = 0; i < kTypeCount; ++i) {
        const QJsonObject t = types.at(i).toObject();
        if (QAbstractButton* b = m_typeGroup->button(i)) {
            b->setText(str(t, "label"));
            b->setToolTip(str(t, "tooltip"));
            setChecked(b, kind == QLatin1String(kTypeKeys[i]));
        }
        if (kind == QLatin1String(kTypeKeys[i])) {
            page = i;
        }
    }
    m_applyAll->setText(str(vm, "apply_all_label"));
    m_applyAll->setVisible(vm.value(QStringLiteral("page_count")).toInt() > 1);
    if (m_stack->currentIndex() != page ||
        m_stack->widget(page)->sizePolicy().verticalPolicy() != QSizePolicy::Preferred ||
        m_stack->widget(page == 0 ? 1 : 0)->sizePolicy().verticalPolicy() != QSizePolicy::Ignored) {
        // A stacked widget is as tall as its tallest page; only the shown page counts here, so
        // the dock does not scroll when everything visible fits (the width stays the widest).
        for (int i = 0; i < m_stack->count(); ++i) {
            QWidget* w = m_stack->widget(i);
            w->setSizePolicy(QSizePolicy::Preferred, i == page ? QSizePolicy::Preferred : QSizePolicy::Ignored);
        }
        m_stack->setCurrentIndex(page);
        m_stack->updateGeometry();
    }

    switch (page) {
    case 0:
        refreshStandard(vm, spec);
        break;
    case 1:
        refreshTemplate(vm, spec);
        break;
    case 2:
        refreshGallery(vm, spec);
        break;
    case 3:
        refreshPanorama(spec);
        break;
    default:
        refreshGang(vm, spec);
        break;
    }
}

void LayoutPanel::refreshStandard(const QJsonObject& vm, const QJsonObject& spec) {
    const QJsonObject s = obj(vm, "standard");
    refreshOrientation(m_stdOrientation, spec);

    const bool borderless = flag(vm, "borderless");
    m_stdForm->setRowVisible(m_stdBorderless, borderless);
    m_stdForm->setRowVisible(m_stdFitToPaper, borderless);
    selectKey(m_stdBorderless, str(spec, "borderless_expand"));
    setChecked(m_stdFitToPaper, flag(spec, "fit_to_scale"));

    const QString centering = str(spec, "centering");
    const QJsonArray centeringOptions = s.value(QStringLiteral("centering_options")).toArray();
    for (int i = 0; i < kCenteringCount; ++i) {
        if (QAbstractButton* b = m_stdCentering->button(i)) {
            setChecked(b, centering == QLatin1String(kCenteringKeys[i]));
            b->setToolTip(str(centeringOptions.at(i).toObject(), "tooltip"));
        }
    }

    const QString criterion = str(spec, "criterion");
    for (int i = 0; i < 3; ++i) {
        if (QAbstractButton* b = m_stdCriterion->button(i)) {
            setChecked(b, criterion == QLatin1String(kCriterionKeys[i]));
        }
    }
    m_stdOriginal->setVisible(flag(s, "has_original"));
    m_stdOriginal->setToolTip(str(s, "original_tooltip"));

    const bool margins = criterion == QStringLiteral("Margin");
    const bool frame = criterion == QStringLiteral("Frame");
    m_stdForm->setRowVisible(m_stdTopBottomRow, margins);
    m_stdForm->setRowVisible(m_stdLeftRightRow, margins);
    m_stdForm->setRowVisible(m_stdFramePreset, frame);
    m_stdForm->setRowVisible(m_stdSizeRow, !margins);
    m_stdForm->setRowVisible(m_stdPositionRow, !margins && flag(s, "show_position"));
    m_stdForm->setRowVisible(m_stdKeepAspect, flag(s, "show_keep_aspect"));

    const QJsonObject m = obj(s, "margins_mm");
    const char* const edges[] = {"top", "bottom", "left", "right"};
    for (int edge = 0; edge < 4; ++edge) {
        m_stdMargin[edge]->setUnit(m_unit);
        m_stdMargin[edge]->setMm(num(m, edges[edge]));
    }

    if (frame) {
        fillCombo(m_stdFramePreset, s.value(QStringLiteral("frame_presets")).toArray(), QString());
        selectKey(m_stdFramePreset, str(s, "frame_preset"), str(s, "frame_preset_custom_label"));
    }

    const QJsonObject rect = obj(spec, "manual_rect_mm");
    for (LengthSpin* spin : {m_stdWidth, m_stdHeight, m_stdX, m_stdY}) {
        spin->setUnit(m_unit);
    }
    m_stdWidth->setMm(num(rect, "width_mm"));
    m_stdHeight->setMm(num(rect, "height_mm"));
    m_stdX->setMm(num(rect, "x_mm"));
    m_stdY->setMm(num(rect, "y_mm"));
    m_stdX->setEnabled(flag(s, "can_x"));
    m_stdY->setEnabled(flag(s, "can_y"));

    setChecked(m_stdKeepAspect, flag(spec, "keep_aspect_ratio"));
    refreshFrameLine(m_stdFrame, obj(s, "frame_line"), spec);
}

void LayoutPanel::refreshTemplate(const QJsonObject& vm, const QJsonObject& spec) {
    const QJsonObject t = obj(vm, "template");
    fillCombo(m_tplCombo, t.value(QStringLiteral("templates")).toArray(), str(spec, "template_id"));
    m_tplCombo->setToolTip(m_tplCombo->currentText());
    refreshOrientation(m_tplOrientation, spec);
    setChecked(m_tplShowFull, flag(spec, "show_full_images"));
    setChecked(m_tplCutMarks, flag(spec, "cut_marks"));
    fillCombo(m_tplCaption, t.value(QStringLiteral("captions")).toArray(), str(spec, "caption_mode"));
    refreshFrameLine(m_tplFrame, obj(t, "frame_line"), spec);
}

void LayoutPanel::refreshGallery(const QJsonObject& vm, const QJsonObject& spec) {
    const QJsonObject g = obj(vm, "gallery");
    m_gwRequired->setText(str(g, "required_paper"));
    const QJsonObject canvas = obj(spec, "canvas_size_mm");
    for (LengthSpin* spin : {m_gwWidth, m_gwHeight, m_gwDepth, m_gwBack}) {
        spin->setUnit(m_unit);
    }
    m_gwWidth->setMm(num(canvas, "width_mm"));
    m_gwHeight->setMm(num(canvas, "height_mm"));
    m_gwDepth->setMm(num(spec, "thickness_mm"));
    m_gwBack->setMm(num(spec, "back_extension_mm"));
    fillCombo(m_gwEffect, g.value(QStringLiteral("effects")).toArray(), str(g, "effect"));
    setChecked(m_gwCutMarks, flag(spec, "cut_marks"));
}

void LayoutPanel::refreshPanorama(const QJsonObject& spec) {
    m_panoWidth->setUnit(m_unit);
    m_panoWidth->setMm(num(spec, "print_width_mm"));
}

void LayoutPanel::refreshGang(const QJsonObject& vm, const QJsonObject& spec) {
    const QJsonObject g = obj(vm, "gang");
    refreshOrientation(m_gangOrientation, spec);
    for (LengthSpin* spin : {m_gangMargin, m_gangGap, m_gangWidth, m_gangHeight}) {
        spin->setUnit(m_unit);
    }
    m_gangMargin->setMm(num(spec, "page_margin_mm"));
    m_gangGap->setMm(num(spec, "nest_gap_mm"));
    setChecked(m_gangRotate, flag(spec, "allow_rotation_in_nest"));
    setChecked(m_gangCutMarks, flag(spec, "cut_marks"));
    refreshFrameLine(m_gangFrame, obj(g, "frame_line"), spec);

    m_gangSizeLabel->setText(str(g, "size_label"));
    fillCombo(m_gangPreset, g.value(QStringLiteral("presets")).toArray(), QString());
    selectKey(m_gangPreset, str(g, "preset"), str(g, "preset_custom_label"));
    const QJsonObject size = obj(g, "size_mm");
    m_gangWidth->setMm(num(size, "width"));
    m_gangHeight->setMm(num(size, "height"));
    setChecked(m_gangKeepAspect, flag(spec, "keep_aspect_ratio"));
    m_gangPack->setVisible(flag(g, "can_pack"));
}

} // namespace lumaprint
