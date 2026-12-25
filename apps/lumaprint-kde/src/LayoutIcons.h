// Icons of the five layout types (Standard, Template, Gallery wrap, Panorama, Gang sheet),
// drawn like the tiles of the egui shell. They follow the colour scheme: text colour normally,
// highlight colour when the button is checked, the disabled text colour when disabled.
#pragma once

#include <QIcon>

namespace lumaprint {

enum class LayoutIconKind { Standard, Template, GalleryWrap, Panorama, GangSheet };

QIcon layoutTypeIcon(LayoutIconKind kind);

} // namespace lumaprint
