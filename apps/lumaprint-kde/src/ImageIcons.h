// Icons of the image actions that no icon theme offers in a fitting form: "Fit image" (the whole
// image inside the frame, bars above and below), "Fill area" (the image overflows the frame) and
// "Remove image from this slot" (a picture with a minus badge, the counterpart of insert-image).
// They are drawn on a 22 × 22 grid like Breeze action icons and follow the colour scheme.
#pragma once

#include <QIcon>

namespace lumaprint {

enum class ImageIconKind { Fit, Fill, RemoveFromSlot };

QIcon imageActionIcon(ImageIconKind kind);

} // namespace lumaprint
