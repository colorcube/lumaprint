// Crop dialog for one pool image (egui crop modal): a preview with the crop frame (edges can be
// dragged), a slider and spin box per edge, and Reset. Changes apply live (Close only).
#pragma once

#include "Bridge.h"

#include <QDialog>

#include <array>

class KMessageWidget;
class QDoubleSpinBox;
class QLabel;
class QPushButton;
class QSlider;

namespace lumaprint {

class CropPreview;

class CropDialog : public QDialog {
    Q_OBJECT
public:
    CropDialog(Bridge* bridge, quint64 imageId, QWidget* parent = nullptr);

private:
    void refresh();
    /// Sets the crop edges [left, top, right, bottom] in percent.
    void applyEdges(const std::array<double, 4>& edges);
    void applyEdge(int index, double percent);

    Bridge* m_bridge;
    quint64 m_imageId;
    CropPreview* m_preview = nullptr;
    std::array<QSlider*, 4> m_sliders{};
    std::array<QDoubleSpinBox*, 4> m_spins{};
    QPushButton* m_reset = nullptr;
    KMessageWidget* m_missing = nullptr;
    std::array<double, 4> m_edges{};
    double m_max = 45.0;
    double m_step = 0.5;
};

} // namespace lumaprint
