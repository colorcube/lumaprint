#include "Widgets.h"

#include <KSeparator>

#include <QColorDialog>
#include <QFont>
#include <QLabel>
#include <QMimeData>
#include <QUrl>
#include <QPainter>
#include <QPixmap>
#include <QSignalBlocker>
#include <QStyle>
#include <QVBoxLayout>

namespace lumaprint {

namespace {
constexpr double kMmPerInch = 25.4;
}

LengthSpin::LengthSpin(QWidget* parent) : QDoubleSpinBox(parent) {
    setKeyboardTracking(false);
    setAccelerated(true);
    applyUnit();
    connect(this, &QDoubleSpinBox::valueChanged, this, [this](double v) {
        if (m_setting) {
            return;
        }
        m_mm = m_unit == QStringLiteral("Inch") ? v * kMmPerInch : v;
        emit mmEdited(m_mm);
    });
}

void LengthSpin::setRangeMm(double minMm, double maxMm) {
    m_minMm = minMm;
    m_maxMm = maxMm;
    applyUnit();
}

void LengthSpin::setUnit(const QString& unit) {
    if (unit == m_unit) {
        return;
    }
    m_unit = unit;
    applyUnit();
}

void LengthSpin::applyUnit() {
    const bool inch = m_unit == QStringLiteral("Inch");
    const QSignalBlocker block(this);
    m_setting = true;
    setDecimals(inch ? 2 : 1);
    setSingleStep(inch ? 0.05 : 0.5);
    setSuffix(inch ? QStringLiteral(" in") : QStringLiteral(" mm"));
    setRange(inch ? m_minMm / kMmPerInch : m_minMm, inch ? m_maxMm / kMmPerInch : m_maxMm);
    setValue(inch ? m_mm / kMmPerInch : m_mm);
    m_setting = false;
}

void LengthSpin::setMm(double mm) {
    m_mm = mm;
    const bool inch = m_unit == QStringLiteral("Inch");
    const QSignalBlocker block(this);
    m_setting = true;
    setValue(inch ? mm / kMmPerInch : mm);
    m_setting = false;
}

double LengthSpin::mm() const {
    return m_mm;
}

void fillCombo(QComboBox* combo, const QJsonArray& options, const QString& current) {
    const QSignalBlocker block(combo);
    combo->clear();
    int selected = -1;
    for (const QJsonValue& v : options) {
        const QJsonObject o = v.toObject();
        if (o.value(QStringLiteral("separator")).toBool()) {
            combo->insertSeparator(combo->count());
            continue;
        }
        const QString key = o.value(QStringLiteral("key")).toVariant().toString();
        combo->addItem(o.value(QStringLiteral("label")).toString(), key);
        const QString tip = o.value(QStringLiteral("tooltip")).toString();
        if (!tip.isEmpty()) {
            combo->setItemData(combo->count() - 1, tip, Qt::ToolTipRole);
        }
        if (o.value(QStringLiteral("enabled")).isBool() && !o.value(QStringLiteral("enabled")).toBool()) {
            combo->setItemData(combo->count() - 1, 0, Qt::UserRole - 1);
        }
        if (key == current) {
            selected = combo->count() - 1;
        }
    }
    combo->setCurrentIndex(selected);
}

QString comboKey(const QComboBox* combo) {
    return combo->currentData().toString();
}

void groupSliderUndo(QSlider* slider, Bridge* bridge) {
    QObject::connect(slider, &QSlider::sliderPressed, bridge,
                     [bridge] { bridge->action(QJsonValue(QStringLiteral("BeginGesture"))); });
    QObject::connect(slider, &QSlider::sliderReleased, bridge,
                     [bridge] { bridge->action(QJsonValue(QStringLiteral("EndGesture"))); });
}

QLabel* sectionLabel(const QString& text, QWidget* parent) {
    auto* label = new QLabel(text, parent);
    QFont f = label->font();
    f.setBold(true);
    label->setFont(f);
    return label;
}

Section::Section(const QString& title, QWidget* parent, bool first) : QWidget(parent) {
    auto* v = new QVBoxLayout(this);
    v->setContentsMargins(0, 0, 0, 0);
    v->setSpacing(style()->pixelMetric(QStyle::PM_LayoutVerticalSpacing));
    if (!first) {
        v->addSpacing(style()->pixelMetric(QStyle::PM_LayoutVerticalSpacing));
        v->addWidget(new KSeparator(Qt::Horizontal, this));
    }
    m_title = sectionLabel(title, this);
    m_title->setVisible(!title.isEmpty());
    v->addWidget(m_title);
    m_body = new QWidget(this);
    v->addWidget(m_body);
}

void Section::setTitle(const QString& title) {
    m_title->setText(title);
    m_title->setVisible(!title.isEmpty());
}

ColorButton::ColorButton(QWidget* parent) : QToolButton(parent) {
    setAutoRaise(false);
    connect(this, &QToolButton::clicked, this, [this] {
        const QColor c = QColorDialog::getColor(m_color, this);
        if (c.isValid()) {
            setColor(c);
            emit colorPicked(c);
        }
    });
    setColor(Qt::black);
}

void ColorButton::setColor(const QColor& color) {
    m_color = color;
    QPixmap pm(22, 14);
    pm.fill(color);
    QPainter p(&pm);
    p.setPen(palette().color(QPalette::Mid));
    p.drawRect(pm.rect().adjusted(0, 0, -1, -1));
    setIcon(QIcon(pm));
    setIconSize(pm.size());
}

QMimeData* payloadMimeData(const QJsonObject& payload) {
    auto* mime = new QMimeData();
    mime->setData(QString::fromLatin1(kPayloadMime), QJsonDocument(payload).toJson(QJsonDocument::Compact));
    return mime;
}

QJsonObject payloadFromMime(const QMimeData* mime) {
    if (!mime || !mime->hasFormat(QString::fromLatin1(kPayloadMime))) {
        return {};
    }
    return QJsonDocument::fromJson(mime->data(QString::fromLatin1(kPayloadMime))).object();
}

QStringList localPathsFromMime(const QMimeData* mime) {
    QStringList out;
    if (!mime || !mime->hasUrls()) {
        return out;
    }
    for (const QUrl& url : mime->urls()) {
        if (url.isLocalFile()) {
            out.append(url.toLocalFile());
        }
    }
    return out;
}

QColor colorFromJson(const QJsonValue& value) {
    const QJsonObject o = value.toObject();
    return QColor(o.value(QStringLiteral("r")).toInt(), o.value(QStringLiteral("g")).toInt(),
                  o.value(QStringLiteral("b")).toInt());
}

QJsonObject colorToJson(const QColor& color) {
    return QJsonObject{{QStringLiteral("r"), color.red()},
                       {QStringLiteral("g"), color.green()},
                       {QStringLiteral("b"), color.blue()}};
}

} // namespace lumaprint
