#include "FrameSizeDialog.h"

#include "Widgets.h"

#include <QCheckBox>
#include <QDialogButtonBox>
#include <QFormLayout>
#include <QHBoxLayout>
#include <QLabel>
#include <QToolButton>
#include <QVBoxLayout>

#include <algorithm>
#include <utility>

namespace lumaprint {

FrameSizeDialog::FrameSizeDialog(Bridge* bridge, const QJsonObject& context, QWidget* parent)
    : QDialog(parent), m_bridge(bridge), m_context(context), m_width(new LengthSpin(this)),
      m_height(new LengthSpin(this)), m_lock(new QCheckBox(T("Lock aspect ratio"), this)),
      m_all(new QCheckBox(T("Apply size to all images on the sheet"), this)) {
    // A fixed frame is sized freely (its proportions are its own); otherwise the image size,
    // optionally locked to the image's aspect ratio.
    m_frame = context.value(QStringLiteral("frame")).toBool();
    setWindowTitle(m_frame ? T("Frame size") : T("Image size"));
    const QString unit = m_bridge->queryObject("state").value(QStringLiteral("display_unit")).toString();
    const QJsonObject size = context.value(QStringLiteral("size_mm")).toObject();
    m_aspect = std::max(0.05, context.value(QStringLiteral("image_aspect")).toDouble(1.5));

    for (LengthSpin* spin : {m_width, m_height}) {
        spin->setUnit(unit);
        spin->setRangeMm(10.0, 800.0);
    }
    m_width->setMm(size.value(QStringLiteral("width_mm")).toDouble(100.0));
    m_height->setMm(size.value(QStringLiteral("height_mm")).toDouble(100.0));
    m_lock->setChecked(context.value(QStringLiteral("keep_aspect")).toBool(true));

    auto* swap = new QToolButton(this);
    swap->setIcon(QIcon::fromTheme(QStringLiteral("object-rotate-right")));
    swap->setToolTip(T("Swap width and height (portrait/landscape)"));
    connect(swap, &QToolButton::clicked, this, [this] {
        const double w = m_width->mm();
        m_width->setMm(m_height->mm());
        m_height->setMm(w);
    });

    auto* sizeRow = new QHBoxLayout();
    sizeRow->addWidget(m_width, 1);
    sizeRow->addWidget(new QLabel(QStringLiteral("×"), this));
    sizeRow->addWidget(m_height, 1);
    sizeRow->addWidget(swap);

    auto* form = new QFormLayout();
    form->addRow(T("Custom size (width × height):"), sizeRow);
    if (m_frame) {
        m_lock->setChecked(false);
        m_lock->hide();
    } else {
        form->addRow(QString(), m_lock);
    }
    const bool gang = context.value(QStringLiteral("layout")).toString() == QStringLiteral("gang");
    m_all->setVisible(gang);
    if (gang) {
        form->addRow(QString(), m_all);
    }

    auto* buttons = new QDialogButtonBox(QDialogButtonBox::Ok | QDialogButtonBox::Cancel, this);
    connect(buttons, &QDialogButtonBox::accepted, this, [this] {
        apply();
        accept();
    });
    connect(buttons, &QDialogButtonBox::rejected, this, &QDialog::reject);

    auto* layout = new QVBoxLayout(this);
    layout->addLayout(form);
    layout->addWidget(buttons);

    connect(m_width, &LengthSpin::mmEdited, this, &FrameSizeDialog::widthEdited);
    connect(m_height, &LengthSpin::mmEdited, this, &FrameSizeDialog::heightEdited);
    connect(m_lock, &QCheckBox::toggled, this, [this](bool on) {
        if (on) {
            widthEdited(m_width->mm());
        }
    });
}

void FrameSizeDialog::widthEdited(double mm) {
    if (m_lock->isChecked()) {
        m_height->setMm(std::clamp(mm / m_aspect, 10.0, 800.0));
    }
}

void FrameSizeDialog::heightEdited(double mm) {
    if (m_lock->isChecked()) {
        m_width->setMm(std::clamp(mm * m_aspect, 10.0, 800.0));
    }
}

void FrameSizeDialog::apply() {
    const int page = m_context.value(QStringLiteral("page_index")).toInt();
    m_bridge->action(QJsonValue(QStringLiteral("BeginGesture")));
    if (!m_frame && m_lock->isChecked() != m_context.value(QStringLiteral("keep_aspect")).toBool(true)) {
        m_bridge->action("SetKeepAspect", QJsonObject{{QStringLiteral("page_index"), page},
                                                      {QStringLiteral("keep"), m_lock->isChecked()}});
    }
    const bool all = m_all->isVisible() && m_all->isChecked();
    m_bridge->action("SetSlotSize",
                     QJsonObject{{QStringLiteral("page_index"), page},
                                 {QStringLiteral("slot_index"),
                                  all ? QJsonValue() : m_context.value(QStringLiteral("slot_index"))},
                                 {QStringLiteral("width_mm"), m_width->mm()},
                                 {QStringLiteral("height_mm"), m_height->mm()},
                                 {QStringLiteral("orient_to_image"), all}});
    m_bridge->action(QJsonValue(QStringLiteral("EndGesture")));
}

} // namespace lumaprint
