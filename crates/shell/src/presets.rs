//! Size and color presets offered in the layout settings: standard photo sizes (metric and
//! US) and the gray tones for frame lines.

use lumaprint_color::Rgb8;
use lumaprint_geom::{DisplayUnit, SizeMm};

/// Standard photo & Fine-Art print size presets (`mm`) selectable per image in `"Sammel"` and `"Standard"` modes.
pub const PHOTO_SIZE_PRESETS_MM: &[(&str, SizeMm)] = &[
    (
        "Contact sheet (30 × 45 mm)",
        SizeMm {
            width_mm: 30.0,
            height_mm: 45.0,
        },
    ),
    (
        "6 × 9 cm (60 × 90 mm)",
        SizeMm {
            width_mm: 60.0,
            height_mm: 90.0,
        },
    ),
    (
        "7 × 10 cm (70 × 100 mm)",
        SizeMm {
            width_mm: 70.0,
            height_mm: 100.0,
        },
    ),
    (
        "9 × 13 cm (89 × 127 mm)",
        SizeMm {
            width_mm: 89.0,
            height_mm: 127.0,
        },
    ),
    (
        "10 × 15 cm (102 × 152 mm)",
        SizeMm {
            width_mm: 102.0,
            height_mm: 152.0,
        },
    ),
    (
        "13 × 18 cm (127 × 178 mm)",
        SizeMm {
            width_mm: 127.0,
            height_mm: 178.0,
        },
    ),
    (
        "15 × 20 cm (152 × 203 mm)",
        SizeMm {
            width_mm: 152.0,
            height_mm: 203.0,
        },
    ),
    (
        "18 × 24 cm (178 × 240 mm)",
        SizeMm {
            width_mm: 178.0,
            height_mm: 240.0,
        },
    ),
    (
        "20 × 30 cm (203 × 305 mm)",
        SizeMm {
            width_mm: 203.0,
            height_mm: 305.0,
        },
    ),
    (
        "DIN A6 (105 × 148 mm)",
        SizeMm {
            width_mm: 105.0,
            height_mm: 148.0,
        },
    ),
    (
        "DIN A5 (148 × 210 mm)",
        SizeMm {
            width_mm: 148.0,
            height_mm: 210.0,
        },
    ),
    (
        "DIN A4 (210 × 297 mm)",
        SizeMm {
            width_mm: 210.0,
            height_mm: 297.0,
        },
    ),
    (
        "Square 10 × 10 cm",
        SizeMm {
            width_mm: 100.0,
            height_mm: 100.0,
        },
    ),
    (
        "Square 15 × 15 cm",
        SizeMm {
            width_mm: 150.0,
            height_mm: 150.0,
        },
    ),
    (
        "Square 20 × 20 cm",
        SizeMm {
            width_mm: 200.0,
            height_mm: 200.0,
        },
    ),
];

/// Standard US / imperial photo & Fine-Art print size presets (`in` converted to exact `mm`).
pub const PHOTO_SIZE_PRESETS_IN: &[(&str, SizeMm)] = &[
    (
        "4 × 6 in (102 × 152 mm)",
        SizeMm {
            width_mm: 101.6,
            height_mm: 152.4,
        },
    ),
    (
        "5 × 7 in (127 × 178 mm)",
        SizeMm {
            width_mm: 127.0,
            height_mm: 177.8,
        },
    ),
    (
        "6 × 8 in (152 × 203 mm)",
        SizeMm {
            width_mm: 152.4,
            height_mm: 203.2,
        },
    ),
    (
        "8 × 10 in (203 × 254 mm)",
        SizeMm {
            width_mm: 203.2,
            height_mm: 254.0,
        },
    ),
    (
        "8 × 12 in (203 × 305 mm)",
        SizeMm {
            width_mm: 203.2,
            height_mm: 304.8,
        },
    ),
    (
        "8.5 × 11 in (US Letter)",
        SizeMm {
            width_mm: 215.9,
            height_mm: 279.4,
        },
    ),
    (
        "11 × 14 in (279 × 356 mm)",
        SizeMm {
            width_mm: 279.4,
            height_mm: 355.6,
        },
    ),
    (
        "12 × 18 in (305 × 457 mm)",
        SizeMm {
            width_mm: 304.8,
            height_mm: 457.2,
        },
    ),
    (
        "13 × 19 in (Super B)",
        SizeMm {
            width_mm: 330.2,
            height_mm: 482.6,
        },
    ),
    (
        "16 × 20 in (406 × 508 mm)",
        SizeMm {
            width_mm: 406.4,
            height_mm: 508.0,
        },
    ),
    (
        "Square 8 × 8 in",
        SizeMm {
            width_mm: 203.2,
            height_mm: 203.2,
        },
    ),
    (
        "Square 12 × 12 in",
        SizeMm {
            width_mm: 304.8,
            height_mm: 304.8,
        },
    ),
];

pub fn photo_size_preset_groups(unit: DisplayUnit) -> [&'static [(&'static str, SizeMm)]; 2] {
    match unit {
        DisplayUnit::Mm => [PHOTO_SIZE_PRESETS_MM, PHOTO_SIZE_PRESETS_IN],
        DisplayUnit::Inch => [PHOTO_SIZE_PRESETS_IN, PHOTO_SIZE_PRESETS_MM],
    }
}

pub fn matches_photo_size_preset(a: SizeMm, b: SizeMm) -> bool {
    let a_min = a.width_mm.min(a.height_mm);
    let a_max = a.width_mm.max(a.height_mm);
    let b_min = b.width_mm.min(b.height_mm);
    let b_max = b.width_mm.max(b.height_mm);
    (a_min - b_min).abs() < 1.2 && (a_max - b_max).abs() < 1.2
}

pub fn match_photo_size_preset_label(size: SizeMm, unit: DisplayUnit) -> Option<&'static str> {
    let [primary, secondary] = photo_size_preset_groups(unit);
    primary
        .iter()
        .chain(secondary.iter())
        .find(|(_, p)| matches_photo_size_preset(size, *p))
        .map(|(lbl, _)| *lbl)
}

/// Built-in gray tone presets (`Grautöne`) for the frame line (`Rahmenlinie`).
pub const FRAME_GRAY_PRESETS: &[(&str, Rgb8)] = &[
    ("Black (0 %)", Rgb8::new(0, 0, 0)),
    ("Anthracite (20 %)", Rgb8::new(51, 51, 51)),
    ("Dark gray (35 %)", Rgb8::new(89, 89, 89)),
    ("Medium gray (50 %)", Rgb8::new(128, 128, 128)),
    ("Silver gray (70 %)", Rgb8::new(179, 179, 179)),
    ("Light gray (85 %)", Rgb8::new(217, 217, 217)),
    ("White (100 %)", Rgb8::new(255, 255, 255)),
];
