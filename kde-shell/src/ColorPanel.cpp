#include "ColorPanel.h"

#include "Widgets.h"

#include <KColorScheme>

#include <QAbstractItemView>
#include <QButtonGroup>
#include <QCheckBox>
#include <QComboBox>
#include <QConicalGradient>
#include <QFileDialog>
#include <QFormLayout>
#include <QHBoxLayout>
#include <QIcon>
#include <QKeyEvent>
#include <QLabel>
#include <QMouseEvent>
#include <QPainter>
#include <QRadialGradient>
#include <QRadioButton>
#include <QSignalBlocker>
#include <QSlider>
#include <QSpinBox>
#include <QToolButton>
#include <QVBoxLayout>

#include <algorithm>
#include <cmath>

namespace lumaprint {

namespace {

QString str(const QJsonObject& o, const char* key) {
    return o.value(QLatin1String(key)).toString();
}

bool flag(const QJsonObject& o, const char* key) {
    return o.value(QLatin1String(key)).toBool();
}

QJsonObject obj(const QJsonObject& o, const char* key) {
    return o.value(QLatin1String(key)).toObject();
}

QJsonArray arr(const QJsonObject& o, const char* key) {
    return o.value(QLatin1String(key)).toArray();
}

int num(const QJsonObject& o, const char* key) {
    return o.value(QLatin1String(key)).toInt();
}

/// A status line: theme icon plus text in the KDE positive / neutral colour.
void setStatus(QLabel* icon, QLabel* text, bool ok, const QString& label, const QString& tooltip) {
    const QIcon ic = ok ? QIcon::fromTheme(QStringLiteral("data-success"), QIcon::fromTheme(QStringLiteral("dialog-ok")))
                        : QIcon::fromTheme(QStringLiteral("data-warning"),
                                           QIcon::fromTheme(QStringLiteral("dialog-warning")));
    const int px = text->fontMetrics().height();
    icon->setPixmap(ic.pixmap(px, px));
    text->setText(label);
    const KColorScheme scheme(QPalette::Active, KColorScheme::Window);
    QPalette pal = text->palette();
    pal.setColor(QPalette::WindowText,
                 scheme.foreground(ok ? KColorScheme::PositiveText : KColorScheme::NeutralText).color());
    text->setPalette(pal);
    icon->setToolTip(tooltip);
    text->setToolTip(tooltip);
}

/// Icon + text status row (returned widget; icon and text via out-parameters).
QWidget* statusRow(QWidget* parent, QLabel** icon, QLabel** text) {
    auto* row = new QWidget(parent);
    auto* h = new QHBoxLayout(row);
    h->setContentsMargins(0, 0, 0, 0);
    *icon = new QLabel(row);
    *text = new QLabel(row);
    (*text)->setWordWrap(true);
    (*text)->setTextInteractionFlags(Qt::TextSelectableByMouse);
    h->addWidget(*icon, 0, Qt::AlignTop);
    h->addWidget(*text, 1);
    return row;
}

void setRange(QSlider* slider, QSpinBox* spin, const QJsonArray& range) {
    const int lo = range.at(0).toInt();
    const int hi = range.at(1).toInt();
    if (lo >= hi) {
        return;
    }
    slider->setRange(lo, hi);
    spin->setRange(lo, hi);
}

} // namespace

// ------------------------------------------------------------------------------------ AbwWheel

AbwWheel::AbwWheel(QWidget* parent) : QWidget(parent) {
    setFocusPolicy(Qt::StrongFocus);
    setCursor(Qt::CrossCursor);
    setSizePolicy(QSizePolicy::Fixed, QSizePolicy::Fixed);
}

void AbwWheel::setRange(int range) {
    m_range = std::max(1, range);
    update();
}

void AbwWheel::setCoords(int x, int y) {
    if (x != m_x || y != m_y) {
        m_x = x;
        m_y = y;
        update();
    }
}

QSize AbwWheel::sizeHint() const {
    const int side = static_cast<int>(kRadius * 2.0) + 16;
    return {side, side};
}

QSize AbwWheel::minimumSizeHint() const {
    return sizeHint();
}

QPointF AbwWheel::center() const {
    return QRectF(rect()).center();
}

void AbwWheel::paintEvent(QPaintEvent* /*event*/) {
    QPainter p(this);
    p.setRenderHint(QPainter::Antialiasing);
    const QPointF c = center();
    const QRectF circle(c.x() - kRadius, c.y() - kRadius, kRadius * 2.0, kRadius * 2.0);

    // Hue ring as the toning axes: right magenta, top yellow, left green, bottom blue
    // (QConicalGradient runs counter-clockwise from 3 o'clock). A GUI control, so sRGB is fine.
    QConicalGradient hue(c, 0.0);
    hue.setColorAt(0.0, QColor(255, 0, 255));
    hue.setColorAt(0.125, QColor(255, 64, 64));
    hue.setColorAt(0.25, QColor(255, 230, 0));
    hue.setColorAt(0.5, QColor(0, 200, 0));
    hue.setColorAt(0.625, QColor(0, 200, 220));
    hue.setColorAt(0.75, QColor(40, 80, 255));
    hue.setColorAt(1.0, QColor(255, 0, 255));
    p.setPen(Qt::NoPen);
    p.setBrush(hue);
    p.drawEllipse(circle);

    // Fade to neutral gray in the centre: toning is subtle near zero.
    QRadialGradient fade(c, kRadius);
    fade.setColorAt(0.0, QColor(128, 128, 128, 255));
    fade.setColorAt(1.0, QColor(128, 128, 128, 40));
    p.setBrush(fade);
    p.drawEllipse(circle);

    const QPalette& pal = palette();
    QColor axis = pal.color(QPalette::WindowText);
    axis.setAlpha(110);
    p.setPen(QPen(axis, 1.0));
    p.drawLine(QPointF(c.x() - kRadius, c.y()), QPointF(c.x() + kRadius, c.y()));
    p.drawLine(QPointF(c.x(), c.y() - kRadius), QPointF(c.x(), c.y() + kRadius));
    p.setBrush(Qt::NoBrush);
    p.setPen(QPen(pal.color(QPalette::Mid), 1.5));
    p.drawEllipse(circle);

    const double range = static_cast<double>(m_range);
    const QPointF dot(c.x() + static_cast<double>(m_x) / range * kRadius,
                      c.y() - static_cast<double>(m_y) / range * kRadius);
    p.setBrush(pal.color(QPalette::Highlight));
    p.setPen(QPen(Qt::white, 1.5));
    p.drawEllipse(dot, 5.5, 5.5);

    if (hasFocus()) {
        p.setBrush(Qt::NoBrush);
        p.setPen(QPen(pal.color(QPalette::Highlight), 1.0, Qt::DotLine));
        p.drawEllipse(circle.adjusted(-3.0, -3.0, 3.0, 3.0));
    }
}

void AbwWheel::pick(const QPointF& pos) {
    const QPointF c = center();
    const double range = static_cast<double>(m_range);
    const double dx = std::round((pos.x() - c.x()) / kRadius * range);
    const double dy = std::round((c.y() - pos.y()) / kRadius * range);
    const int x = static_cast<int>(std::clamp(dx, -range, range));
    const int y = static_cast<int>(std::clamp(dy, -range, range));
    emitIfMoved(x, y);
}

void AbwWheel::emitIfMoved(int x, int y) {
    if (x == m_x && y == m_y) {
        return;
    }
    m_x = x;
    m_y = y;
    update();
    emit moved(x, y);
}

void AbwWheel::mousePressEvent(QMouseEvent* event) {
    if (event->button() != Qt::LeftButton) {
        QWidget::mousePressEvent(event);
        return;
    }
    m_dragging = true;
    emit dragStarted();
    pick(event->position());
}

void AbwWheel::mouseMoveEvent(QMouseEvent* event) {
    if (m_dragging) {
        pick(event->position());
    }
}

void AbwWheel::mouseReleaseEvent(QMouseEvent* event) {
    if (event->button() == Qt::LeftButton && m_dragging) {
        m_dragging = false;
        emit dragFinished();
    }
}

void AbwWheel::keyPressEvent(QKeyEvent* event) {
    int x = m_x;
    int y = m_y;
    switch (event->key()) {
    case Qt::Key_Left: --x; break;
    case Qt::Key_Right: ++x; break;
    case Qt::Key_Up: ++y; break;
    case Qt::Key_Down: --y; break;
    case Qt::Key_Home: x = 0; y = 0; break;
    default: QWidget::keyPressEvent(event); return;
    }
    emitIfMoved(std::clamp(x, -m_range, m_range), std::clamp(y, -m_range, m_range));
}

// ---------------------------------------------------------------------------------- ColorPanel

ColorPanel::ColorPanel(Bridge* bridge, QWidget* parent) : QWidget(parent), m_bridge(bridge) {
    build();
    connect(m_bridge, &Bridge::changed, this, &ColorPanel::refresh);
    refresh();
}

void ColorPanel::op(const char* name, const QJsonObject& args) {
    const quint64 before = m_bridge->generation();
    m_bridge->query(name, args);
    m_bridge->notifyIfChanged();
    if (m_bridge->generation() == before) {
        refresh();
    }
}

void ColorPanel::browseIcc() {
    const QString filter = T("ICC color profiles") + QStringLiteral(" (*.icc *.icm *.ICC *.ICM);;") +
                           T("All files") + QStringLiteral(" (*)");
    const QString path = QFileDialog::getOpenFileName(this, T("Select ICC paper profile"), m_browseDir, filter);
    if (!path.isEmpty()) {
        op("color.set_icc_profile", QJsonObject{{QStringLiteral("path"), path}});
    }
}

QWidget* ColorPanel::abwSlider(const QString& field, QSlider** slider, QSpinBox** spin) {
    auto* row = new QWidget(this);
    auto* h = new QHBoxLayout(row);
    h->setContentsMargins(0, 0, 0, 0);
    auto* s = new QSlider(Qt::Horizontal, row);
    s->setPageStep(5);
    auto* sp = new QSpinBox(row);
    sp->setKeyboardTracking(false);
    h->addWidget(s, 1);
    h->addWidget(sp);
    groupSliderUndo(s, m_bridge);
    const auto send = [this, field](int v) { op("color.abw", QJsonObject{{field, v}}); };
    connect(s, &QSlider::valueChanged, this, send);
    connect(sp, &QSpinBox::valueChanged, this, send);
    *slider = s;
    *spin = sp;
    return row;
}

void ColorPanel::build() {
    auto* root = new QVBoxLayout(this);

    // ----- colour management
    auto* cmSection = new Section(T("Color management"), this, true);
    m_cmGroup = cmSection->body();
    m_form = new QFormLayout(m_cmGroup);
    m_form->setContentsMargins(0, 0, 0, 0);
    root->addWidget(cmSection);

    auto* viewRow = new QWidget(m_cmGroup);
    auto* viewLayout = new QHBoxLayout(viewRow);
    viewLayout->setContentsMargins(0, 0, 0, 0);
    m_viewNormal = new QRadioButton(T("Normal"), viewRow);
    m_viewAdvanced = new QRadioButton(T("Advanced"), viewRow);
    viewLayout->addWidget(m_viewNormal);
    viewLayout->addWidget(m_viewAdvanced);
    viewLayout->addStretch(1);
    auto* viewGroup = new QButtonGroup(viewRow);
    viewGroup->addButton(m_viewNormal);
    viewGroup->addButton(m_viewAdvanced);
    connect(m_viewNormal, &QRadioButton::toggled, this, [this](bool on) {
        if (on) {
            op("color.set_advanced", QJsonObject{{QStringLiteral("value"), false}});
        }
    });
    connect(m_viewAdvanced, &QRadioButton::toggled, this, [this](bool on) {
        if (on) {
            op("color.set_advanced", QJsonObject{{QStringLiteral("value"), true}});
        }
    });
    m_form->addRow(T("View:"), viewRow);

    m_modeBox = new QWidget(m_cmGroup);
    m_modeLayout = new QVBoxLayout(m_modeBox);
    m_modeLayout->setContentsMargins(0, 0, 0, 0);
    m_modeGroup = new QButtonGroup(m_modeBox);
    connect(m_modeGroup, &QButtonGroup::idClicked, this, [this](int id) {
        if (id >= 0 && id < m_modeKeys.size()) {
            op("color.set_mode", QJsonObject{{QStringLiteral("key"), m_modeKeys.at(id)}});
        }
    });
    m_form->addRow(T("Color mode:"), m_modeBox);

    // Normal view: active profile / output summary.
    m_summaryRow = new QWidget(m_cmGroup);
    {
        auto* h = new QHBoxLayout(m_summaryRow);
        h->setContentsMargins(0, 0, 0, 0);
        m_summaryIcon = new QLabel(m_summaryRow);
        m_summaryText = new QLabel(m_summaryRow);
        m_summaryText->setWordWrap(true);
        m_summaryChoose = new QToolButton(m_summaryRow);
        m_summaryChoose->setText(T("Choose ICC…"));
        m_summaryChoose->setIcon(QIcon::fromTheme(QStringLiteral("document-open")));
        m_summaryChoose->setToolButtonStyle(Qt::ToolButtonTextBesideIcon);
        m_summaryChoose->setToolTip(T("Load your own .icc / .icm profile file"));
        connect(m_summaryChoose, &QToolButton::clicked, this, &ColorPanel::browseIcc);
        h->addWidget(m_summaryIcon, 0, Qt::AlignTop);
        h->addWidget(m_summaryText, 1);
        h->addWidget(m_summaryChoose);
    }
    m_summaryLabel = new QLabel(m_cmGroup);
    m_form->addRow(m_summaryLabel, m_summaryRow);

    // Advanced view, printer-managed colour.
    m_printerSpace = new QComboBox(m_cmGroup);
    connect(m_printerSpace, &QComboBox::activated, this, [this] {
        op("color.set_printer_space", QJsonObject{{QStringLiteral("key"), comboKey(m_printerSpace)}});
    });
    m_form->addRow(T("Intent / color space:"), m_printerSpace);

    // Advanced view, ICC.
    m_iccAutoRow = new QWidget(m_cmGroup);
    {
        auto* h = new QHBoxLayout(m_iccAutoRow);
        h->setContentsMargins(0, 0, 0, 0);
        m_iccAuto = new QRadioButton(m_iccAutoRow);
        m_iccManual = new QRadioButton(m_iccAutoRow);
        h->addWidget(m_iccAuto);
        h->addWidget(m_iccManual);
        h->addStretch(1);
        auto* g = new QButtonGroup(m_iccAutoRow);
        g->addButton(m_iccAuto);
        g->addButton(m_iccManual);
        connect(m_iccAuto, &QRadioButton::toggled, this, [this](bool on) {
            if (on) {
                op("color.set_icc_auto", QJsonObject{{QStringLiteral("value"), true}});
            }
        });
        connect(m_iccManual, &QRadioButton::toggled, this, [this](bool on) {
            if (on) {
                op("color.set_icc_auto", QJsonObject{{QStringLiteral("value"), false}});
            }
        });
    }
    m_form->addRow(T("ICC profile:"), m_iccAutoRow);

    m_iccManualRow = new QWidget(m_cmGroup);
    {
        auto* h = new QHBoxLayout(m_iccManualRow);
        h->setContentsMargins(0, 0, 0, 0);
        m_iccCombo = new QComboBox(m_iccManualRow);
        m_iccCombo->setSizeAdjustPolicy(QComboBox::AdjustToMinimumContentsLengthWithIcon);
        m_iccCombo->setMinimumContentsLength(16);
        m_iccCombo->setMaxVisibleItems(20);
        connect(m_iccCombo, &QComboBox::activated, this, [this] {
            const QString key = comboKey(m_iccCombo);
            if (!key.isEmpty()) {
                op("color.set_icc_profile", QJsonObject{{QStringLiteral("path"), key}});
            }
        });
        m_iccBrowse = new QToolButton(m_iccManualRow);
        m_iccBrowse->setIcon(QIcon::fromTheme(QStringLiteral("document-open")));
        m_iccBrowse->setToolTip(T("Load an ICC profile file (.icc / .icm) from disk…"));
        connect(m_iccBrowse, &QToolButton::clicked, this, &ColorPanel::browseIcc);
        h->addWidget(m_iccCombo, 1);
        h->addWidget(m_iccBrowse);
    }
    m_form->addRow(T("Manual ICC:"), m_iccManualRow);

    m_activeProfile = new QLabel(m_cmGroup);
    m_activeProfile->setWordWrap(true);
    m_activeProfile->setTextInteractionFlags(Qt::TextSelectableByMouse);
    {
        QFont f = m_activeProfile->font();
        f.setBold(true);
        m_activeProfile->setFont(f);
    }
    m_form->addRow(T("Active profile:"), m_activeProfile);

    m_intent = new QComboBox(m_cmGroup);
    connect(m_intent, &QComboBox::activated, this,
            [this] { op("color.set_intent", QJsonObject{{QStringLiteral("key"), comboKey(m_intent)}}); });
    m_form->addRow(T("Rendering intent:"), m_intent);

    m_bpc = new QCheckBox(T("Enabled (BPC)"), m_cmGroup);
    connect(m_bpc, &QCheckBox::toggled, this,
            [this](bool on) { op("color.set_bpc", QJsonObject{{QStringLiteral("value"), on}}); });
    m_form->addRow(T("Black point comp.:"), m_bpc);

    m_noteRow = statusRow(m_cmGroup, &m_noteIcon, &m_noteText);
    m_form->addRow(T("Note:"), m_noteRow);

    m_driverRow = statusRow(m_cmGroup, &m_driverIcon, &m_driverText);
    m_form->addRow(T("Driver status:"), m_driverRow);

    m_sharpening = new QComboBox(m_cmGroup);
    connect(m_sharpening, &QComboBox::activated, this, [this] {
        op("color.set_sharpening", QJsonObject{{QStringLiteral("key"), comboKey(m_sharpening)}});
    });
    m_form->addRow(T("Output sharpening:"), m_sharpening);

    m_dithering = new QCheckBox(m_cmGroup);
    connect(m_dithering, &QCheckBox::toggled, this,
            [this](bool on) { op("color.set_dithering", QJsonObject{{QStringLiteral("value"), on}}); });
    m_form->addRow(T("Dithering:"), m_dithering);

    // ----- Advanced B&W
    m_abwGroup = new Section(T("Black & white (Advanced B&W)"), this);
    auto* abwForm = new QFormLayout(m_abwGroup->body());
    abwForm->setContentsMargins(0, 0, 0, 0);
    root->addWidget(m_abwGroup);

    m_presetBox = new QWidget(m_abwGroup);
    {
        auto* h = new QHBoxLayout(m_presetBox);
        h->setContentsMargins(0, 0, 0, 0);
        h->setSpacing(2);
        h->addStretch(1);
    }
    m_presetGroup = new QButtonGroup(m_presetBox);
    m_presetGroup->setExclusive(true);
    connect(m_presetGroup, &QButtonGroup::idClicked, this, [this](int id) {
        if (id >= 0 && id < m_presetKeys.size()) {
            op("color.abw_preset", QJsonObject{{QStringLiteral("key"), m_presetKeys.at(id)}});
        }
    });
    abwForm->addRow(T("Tone:"), m_presetBox);

    m_midtone = new QComboBox(m_abwGroup);
    connect(m_midtone, &QComboBox::activated, this,
            [this] { op("color.abw", QJsonObject{{QStringLiteral("midtone"), comboKey(m_midtone)}}); });
    abwForm->addRow(T("Midtone:"), m_midtone);

    auto* wheelBox = new QWidget(m_abwGroup);
    {
        auto* v = new QVBoxLayout(wheelBox);
        v->setContentsMargins(0, 0, 0, 0);
        m_wheel = new AbwWheel(wheelBox);
        m_wheel->setToolTip(T("Drag to tone the black & white print: horizontal green – magenta, "
                              "vertical blue – yellow. Arrow keys move in single steps."));
        v->addWidget(m_wheel, 0, Qt::AlignLeft);
        auto* hv = new QHBoxLayout();
        m_wheelX = new QSpinBox(wheelBox);
        m_wheelY = new QSpinBox(wheelBox);
        for (QSpinBox* s : {m_wheelX, m_wheelY}) {
            s->setKeyboardTracking(false);
        }
        m_wheelX->setPrefix(QStringLiteral("H: "));
        m_wheelY->setPrefix(QStringLiteral("V: "));
        m_wheelX->setToolTip(T("Horizontal toning: green (−) to magenta (+)"));
        m_wheelY->setToolTip(T("Vertical toning: blue (−) to yellow (+)"));
        hv->addWidget(m_wheelX);
        hv->addWidget(m_wheelY);
        hv->addStretch(1);
        v->addLayout(hv);
        connect(m_wheel, &AbwWheel::dragStarted, this,
                [this] { m_bridge->action(QJsonValue(QStringLiteral("BeginGesture"))); });
        connect(m_wheel, &AbwWheel::dragFinished, this,
                [this] { m_bridge->action(QJsonValue(QStringLiteral("EndGesture"))); });
        connect(m_wheel, &AbwWheel::moved, this, [this](int x, int y) {
            op("color.abw_wheel", QJsonObject{{QStringLiteral("x"), x}, {QStringLiteral("y"), y}});
        });
        connect(m_wheelX, &QSpinBox::valueChanged, this,
                [this](int v) { op("color.abw", QJsonObject{{QStringLiteral("circle_x"), v}}); });
        connect(m_wheelY, &QSpinBox::valueChanged, this,
                [this](int v) { op("color.abw", QJsonObject{{QStringLiteral("circle_y"), v}}); });
    }
    abwForm->addRow(T("2D color wheel:"), wheelBox);

    abwForm->addRow(T("Brightness:"), abwSlider(QStringLiteral("brightness"), &m_brightness, &m_brightnessSpin));
    abwForm->addRow(T("Contrast:"), abwSlider(QStringLiteral("contrast"), &m_contrast, &m_contrastSpin));
    abwForm->addRow(T("Shadow tonality:"), abwSlider(QStringLiteral("shadow_toning"), &m_shadow, &m_shadowSpin));
    abwForm->addRow(T("Highlight tonality:"),
                    abwSlider(QStringLiteral("highlight_toning"), &m_highlight, &m_highlightSpin));
    abwForm->addRow(T("Max. optical density:"),
                    abwSlider(QStringLiteral("max_optical_density"), &m_density, &m_densitySpin));

    m_highlightShift = new QComboBox(m_abwGroup);
    connect(m_highlightShift, &QComboBox::activated, this, [this] {
        op("color.abw", QJsonObject{{QStringLiteral("highlight_shift"), comboKey(m_highlightShift)}});
    });
    abwForm->addRow(T("Highlight point shift:"), m_highlightShift);

    // ----- soft proof
    auto* spSection = new Section(T("Soft proof"), this);
    QWidget* spGroup = spSection->body();
    auto* spForm = new QFormLayout(spGroup);
    spForm->setContentsMargins(0, 0, 0, 0);
    root->addWidget(spSection);
    m_spEnabled = new QCheckBox(T("Soft proof"), spGroup);
    m_spPaperWhite = new QCheckBox(T("Simulate paper white"), spGroup);
    m_spLight = new QComboBox(spGroup);
    m_spGamut = new QCheckBox(T("Gamut warning"), spGroup);
    spForm->addRow(m_spEnabled);
    spForm->addRow(m_spPaperWhite);
    spForm->addRow(T("Viewing light:"), m_spLight);
    spForm->addRow(m_spGamut);
    connect(m_spEnabled, &QCheckBox::toggled, this,
            [this](bool on) { op("color.softproof", QJsonObject{{QStringLiteral("enabled"), on}}); });
    connect(m_spPaperWhite, &QCheckBox::toggled, this,
            [this](bool on) { op("color.softproof", QJsonObject{{QStringLiteral("paper_white"), on}}); });
    connect(m_spGamut, &QCheckBox::toggled, this,
            [this](bool on) { op("color.softproof", QJsonObject{{QStringLiteral("gamut_warning"), on}}); });
    connect(m_spLight, &QComboBox::activated, this, [this] {
        op("color.softproof", QJsonObject{{QStringLiteral("viewing_light"), comboKey(m_spLight)}});
    });

    root->addStretch(1);
}

void ColorPanel::refreshModes(const QJsonObject& vm) {
    const QJsonArray modes = arr(vm, "modes");
    QStringList keys;
    for (const QJsonValue& m : modes) {
        keys << str(m.toObject(), "key");
    }
    if (keys != m_modeKeys) {
        // Structure changed (Normal <-> Advanced): rebuild the radio list. deleteLater() because
        // this may run inside a clicked() of one of these buttons.
        for (QAbstractButton* b : m_modeGroup->buttons()) {
            m_modeGroup->removeButton(b);
            b->hide();
            b->deleteLater();
        }
        m_modeKeys = keys;
        for (int i = 0; i < keys.size(); ++i) {
            auto* rb = new QRadioButton(m_modeBox);
            m_modeLayout->addWidget(rb);
            m_modeGroup->addButton(rb, i);
        }
    }
    const QString current = str(vm, "mode");
    for (int i = 0; i < modes.size(); ++i) {
        QAbstractButton* b = m_modeGroup->button(i);
        if (b == nullptr) {
            continue;
        }
        const QSignalBlocker block(b);
        b->setText(str(modes.at(i).toObject(), "label"));
        b->setChecked(m_modeKeys.value(i) == current);
    }
    // A legacy mode (e.g. Grayscale) that is not listed: no radio checked.
    if (!m_modeKeys.contains(current)) {
        m_modeGroup->setExclusive(false);
        for (QAbstractButton* b : m_modeGroup->buttons()) {
            const QSignalBlocker block(b);
            b->setChecked(false);
        }
        m_modeGroup->setExclusive(true);
    }
}

void ColorPanel::refreshAbw(const QJsonObject& abw) {
    const bool visible = flag(abw, "visible");
    m_abwGroup->setVisible(visible);
    if (!visible) {
        return;
    }

    // Tone presets: built once (fixed list), checked state on every refresh.
    if (m_presetKeys.isEmpty()) {
        auto* h = qobject_cast<QHBoxLayout*>(m_presetBox->layout());
        int i = 0;
        for (const QJsonValue& v : arr(abw, "presets")) {
            const QJsonObject o = v.toObject();
            auto* b = new QToolButton(m_presetBox);
            b->setText(str(o, "label"));
            b->setCheckable(true);
            b->setAutoRaise(false);
            if (h != nullptr) {
                h->insertWidget(i, b);
            }
            m_presetGroup->addButton(b, i);
            m_presetKeys << str(o, "key");
            ++i;
        }
    }
    const int presetIdx = static_cast<int>(m_presetKeys.indexOf(str(abw, "preset")));
    m_presetGroup->setExclusive(false);
    for (QAbstractButton* b : m_presetGroup->buttons()) {
        const QSignalBlocker block(b);
        b->setChecked(m_presetGroup->id(b) == presetIdx);
    }
    m_presetGroup->setExclusive(true);

    fillCombo(m_midtone, arr(abw, "midtones"), str(abw, "midtone"));
    fillCombo(m_highlightShift, arr(abw, "highlight_shifts"), str(abw, "highlight_shift"));

    const int range = num(abw, "wheel_range");
    const int x = num(abw, "circle_x");
    const int y = num(abw, "circle_y");
    m_wheel->setRange(range);
    m_wheel->setCoords(x, y);
    for (QSpinBox* s : {m_wheelX, m_wheelY}) {
        const QSignalBlocker block(s);
        s->setRange(-range, range);
    }
    {
        const QSignalBlocker bx(m_wheelX);
        const QSignalBlocker by(m_wheelY);
        m_wheelX->setValue(x);
        m_wheelY->setValue(y);
    }

    const QJsonArray tone = arr(abw, "tone_range");
    const QJsonArray density = arr(abw, "density_range");
    const struct {
        QSlider* slider;
        QSpinBox* spin;
        const char* field;
        const QJsonArray* range;
    } rows[] = {
        {m_brightness, m_brightnessSpin, "brightness", &tone},
        {m_contrast, m_contrastSpin, "contrast", &tone},
        {m_shadow, m_shadowSpin, "shadow_toning", &tone},
        {m_highlight, m_highlightSpin, "highlight_toning", &tone},
        {m_density, m_densitySpin, "max_optical_density", &density},
    };
    for (const auto& r : rows) {
        const QSignalBlocker bs(r.slider);
        const QSignalBlocker bp(r.spin);
        setRange(r.slider, r.spin, *r.range);
        const int v = num(abw, r.field);
        r.slider->setValue(v);
        r.spin->setValue(v);
    }
}

void ColorPanel::refreshSoftproof(const QJsonObject& sp) {
    const bool enabled = flag(sp, "enabled");
    {
        const QSignalBlocker b(m_spEnabled);
        m_spEnabled->setChecked(enabled);
        m_spEnabled->setToolTip(str(sp, "enabled_tooltip"));
    }
    {
        const QSignalBlocker b(m_spPaperWhite);
        m_spPaperWhite->setChecked(flag(sp, "paper_white"));
        m_spPaperWhite->setEnabled(enabled);
        m_spPaperWhite->setToolTip(str(sp, "paper_white_tooltip"));
    }
    fillCombo(m_spLight, arr(sp, "viewing_lights"), str(sp, "viewing_light"));
    m_spLight->setEnabled(enabled);
    {
        const QSignalBlocker b(m_spGamut);
        m_spGamut->setChecked(flag(sp, "gamut_warning"));
        m_spGamut->setToolTip(str(sp, "gamut_warning_tooltip"));
    }
}

void ColorPanel::refresh() {
    const QJsonObject vm = m_bridge->queryObject("color_panel");
    if (vm.isEmpty()) {
        return;
    }
    m_browseDir = str(vm, "browse_dir");
    const bool advanced = flag(vm, "advanced");

    {
        const QSignalBlocker bn(m_viewNormal);
        const QSignalBlocker ba(m_viewAdvanced);
        m_viewNormal->setChecked(!advanced);
        m_viewAdvanced->setChecked(advanced);
        m_viewNormal->setToolTip(str(vm, "normal_tooltip"));
        m_viewAdvanced->setToolTip(str(vm, "advanced_tooltip"));
    }
    refreshModes(vm);

    // Normal view summary.
    const QJsonObject summary = obj(vm, "summary");
    const bool summaryVisible = flag(summary, "visible");
    m_form->setRowVisible(m_summaryRow, summaryVisible);
    if (summaryVisible) {
        m_summaryLabel->setText(str(summary, "label"));
        setStatus(m_summaryIcon, m_summaryText, flag(summary, "ok"), str(summary, "text"), str(summary, "tooltip"));
        m_summaryChoose->setVisible(flag(summary, "choose_icc"));
    }

    // Printer-managed colour space.
    const QJsonObject ps = obj(vm, "printer_space");
    const bool psVisible = flag(ps, "visible");
    m_form->setRowVisible(m_printerSpace, psVisible);
    if (psVisible) {
        fillCombo(m_printerSpace, arr(ps, "options"), str(ps, "current"));
        m_printerSpace->setToolTip(str(ps, "badge_tooltip"));
    }

    // ICC selection.
    const QJsonObject icc = obj(vm, "icc");
    const bool iccVisible = flag(icc, "visible");
    const bool autoIcc = flag(icc, "auto");
    m_form->setRowVisible(m_iccAutoRow, iccVisible);
    m_form->setRowVisible(m_iccManualRow, iccVisible && !autoIcc);
    m_form->setRowVisible(m_activeProfile, iccVisible);
    m_form->setRowVisible(m_intent, iccVisible);
    m_form->setRowVisible(m_bpc, iccVisible);
    if (iccVisible) {
        {
            const QSignalBlocker ba(m_iccAuto);
            const QSignalBlocker bm(m_iccManual);
            m_iccAuto->setText(str(icc, "auto_label"));
            m_iccAuto->setToolTip(str(icc, "auto_tooltip"));
            m_iccManual->setText(str(icc, "manual_label"));
            m_iccManual->setToolTip(str(icc, "manual_tooltip"));
            m_iccAuto->setChecked(autoIcc);
            m_iccManual->setChecked(!autoIcc);
        }
        if (!autoIcc && !m_iccCombo->view()->isVisible()) {
            fillCombo(m_iccCombo, arr(icc, "profiles"), str(icc, "current"));
            m_iccCombo->setPlaceholderText(str(icc, "placeholder"));
            m_iccCombo->setToolTip(m_iccCombo->currentData(Qt::ToolTipRole).toString());
        }
        m_activeProfile->setText(str(icc, "active_text"));
        m_activeProfile->setToolTip(str(icc, "active_tooltip"));
        fillCombo(m_intent, arr(icc, "intents"), str(icc, "intent"));
        const QSignalBlocker b(m_bpc);
        m_bpc->setChecked(flag(icc, "bpc"));
    }

    // Calibration note.
    const QJsonObject note = obj(vm, "note");
    const bool noteVisible = flag(note, "visible");
    m_form->setRowVisible(m_noteRow, noteVisible);
    if (noteVisible) {
        setStatus(m_noteIcon, m_noteText, false, str(note, "text"), str(note, "tooltip"));
    }

    // Driver status: the printer LUT badge in printer-managed mode, else the driver state.
    const QJsonObject driver = obj(vm, "driver");
    if (psVisible) {
        m_form->setRowVisible(m_driverRow, true);
        setStatus(m_driverIcon, m_driverText, true, str(ps, "badge"), str(ps, "badge_tooltip"));
    } else if (flag(driver, "visible")) {
        m_form->setRowVisible(m_driverRow, true);
        setStatus(m_driverIcon, m_driverText, flag(driver, "ok"), str(driver, "text"), str(driver, "tooltip"));
    } else {
        m_form->setRowVisible(m_driverRow, false);
    }

    fillCombo(m_sharpening, arr(vm, "sharpenings"), str(vm, "sharpening"));

    const QJsonObject dith = obj(vm, "dithering");
    const bool dithVisible = flag(dith, "visible");
    m_form->setRowVisible(m_dithering, dithVisible);
    if (dithVisible) {
        const QSignalBlocker b(m_dithering);
        m_dithering->setText(str(dith, "label"));
        m_dithering->setToolTip(str(dith, "tooltip"));
        m_dithering->setChecked(flag(dith, "checked"));
    }

    refreshAbw(obj(vm, "abw"));
    refreshSoftproof(obj(vm, "softproof"));
}

} // namespace lumaprint
