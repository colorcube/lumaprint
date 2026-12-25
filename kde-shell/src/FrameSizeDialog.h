// "Custom size…" of a frame (gang sheet and standard layout): width × height with the aspect
// ratio of the image locked or free. The presets live in the context menu itself.
#pragma once

#include "Bridge.h"

#include <QDialog>
#include <QJsonObject>

class QCheckBox;

namespace lumaprint {

class LengthSpin;

class FrameSizeDialog : public QDialog {
    Q_OBJECT
public:
    /// `context` is the answer of the "context" canvas event (SlotContext).
    FrameSizeDialog(Bridge* bridge, const QJsonObject& context, QWidget* parent = nullptr);

private:
    void widthEdited(double mm);
    void heightEdited(double mm);
    void apply();

    Bridge* m_bridge;
    QJsonObject m_context;
    double m_aspect = 1.5;
    bool m_frame = false; // fixed frame of a standard sheet: no aspect lock
    LengthSpin* m_width;
    LengthSpin* m_height;
    QCheckBox* m_lock;
    QCheckBox* m_all;
};

} // namespace lumaprint
