// Small shared widgets and helpers for the panels of lumaprint-kde.
#pragma once

#include "Bridge.h"

#include <QComboBox>
#include <QDoubleSpinBox>
#include <QJsonArray>
#include <QSlider>
#include <QToolButton>

class QFormLayout;
class QMimeData;
class QLabel;

namespace lumaprint {

/// A length input stored in millimetres and shown in the display unit ("Mm" or "Inch" as the
/// document's `display_unit`). Emits mmEdited() only for user edits (not for setMm()).
class LengthSpin : public QDoubleSpinBox {
    Q_OBJECT
public:
    explicit LengthSpin(QWidget* parent = nullptr);

    /// Range in millimetres.
    void setRangeMm(double minMm, double maxMm);
    /// "Mm" or "Inch".
    void setUnit(const QString& unit);
    void setMm(double mm);
    double mm() const;

signals:
    void mmEdited(double mm);

private:
    void applyUnit();
    QString m_unit = QStringLiteral("Mm");
    double m_minMm = 0.0;
    double m_maxMm = 1000.0;
    double m_mm = 0.0;
    bool m_setting = false;
};

/// Fills `combo` with `[{ "key": …, "label": … }, …]` (an entry with `"separator": true` adds a
/// separator) and selects `current`; signals are blocked while filling. The key is stored as
/// item data (Qt::UserRole).
void fillCombo(QComboBox* combo, const QJsonArray& options, const QString& current);
/// Selected key of a combo filled with fillCombo().
QString comboKey(const QComboBox* combo);

/// Groups the value changes of a slider drag into one undo step (BeginGesture/EndGesture).
void groupSliderUndo(QSlider* slider, Bridge* bridge);

/// A bold section caption like Kirigami's FormLayout section headers.
QLabel* sectionLabel(const QString& text, QWidget* parent = nullptr);

/// A titled section without a frame, as KDE's HIG recommends over group boxes and like the
/// section headers of the egui docks: a separator line (unless it is the first section), a bold
/// heading and the body below. Put the section's layout on body(); hiding the section hides
/// the heading too.
class Section : public QWidget {
public:
    Section(const QString& title, QWidget* parent, bool first = false);
    QWidget* body() const { return m_body; }
    void setTitle(const QString& title);

private:
    QLabel* m_title;
    QWidget* m_body;
};

/// Colour swatch button showing `color`; clicking opens QColorDialog and emits colorPicked().
class ColorButton : public QToolButton {
    Q_OBJECT
public:
    explicit ColorButton(QWidget* parent = nullptr);
    void setColor(const QColor& color);
    QColor color() const { return m_color; }

signals:
    void colorPicked(const QColor& color);

private:
    QColor m_color;
};

/// MIME type of LumaPrint drag payloads (DragPayload JSON: {"PoolImage": id},
/// {"PageSlot": {...}}, {"ReorderPage": n}).
inline constexpr const char* kPayloadMime = "application/x-lumaprint-payload";
QMimeData* payloadMimeData(const QJsonObject& payload);
/// The payload of a drag, or an empty object.
QJsonObject payloadFromMime(const QMimeData* mime);
/// Local image files and folders of a drag from a file manager.
QStringList localPathsFromMime(const QMimeData* mime);

/// `{"r":…, "g":…, "b":…}` (Rgb8 in the document) <-> QColor.
QColor colorFromJson(const QJsonValue& value);
QJsonObject colorToJson(const QColor& color);

} // namespace lumaprint
