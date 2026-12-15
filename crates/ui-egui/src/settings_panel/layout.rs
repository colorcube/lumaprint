//! Layout settings section: layout type, sizes, margins, frames and captions.

use crate::*;

/// Standard photo & Fine-Art print size presets (`mm`) selectable per image in `"Sammel"` and `"Standard"` modes.
pub(crate) const PHOTO_SIZE_PRESETS_MM: &[(&str, SizeMm)] = &[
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
pub(crate) const PHOTO_SIZE_PRESETS_IN: &[(&str, SizeMm)] = &[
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

pub(crate) fn photo_size_preset_groups(
    unit: DisplayUnit,
) -> [&'static [(&'static str, SizeMm)]; 2] {
    match unit {
        DisplayUnit::Mm => [PHOTO_SIZE_PRESETS_MM, PHOTO_SIZE_PRESETS_IN],
        DisplayUnit::Inch => [PHOTO_SIZE_PRESETS_IN, PHOTO_SIZE_PRESETS_MM],
    }
}

pub(crate) fn matches_photo_size_preset(a: SizeMm, b: SizeMm) -> bool {
    let a_min = a.width_mm.min(a.height_mm);
    let a_max = a.width_mm.max(a.height_mm);
    let b_min = b.width_mm.min(b.height_mm);
    let b_max = b.width_mm.max(b.height_mm);
    (a_min - b_min).abs() < 1.2 && (a_max - b_max).abs() < 1.2
}

pub(crate) fn match_photo_size_preset_label(
    size: SizeMm,
    unit: DisplayUnit,
) -> Option<&'static str> {
    let [primary, secondary] = photo_size_preset_groups(unit);
    primary
        .iter()
        .chain(secondary.iter())
        .find(|(_, p)| matches_photo_size_preset(size, *p))
        .map(|(lbl, _)| *lbl)
}

/// Built-in gray tone presets (`Grautöne`) for the frame line (`Rahmenlinie`).
pub(crate) const FRAME_GRAY_PRESETS: &[(&str, Rgb8)] = &[
    ("Black (0 %)", Rgb8::new(0, 0, 0)),
    ("Anthracite (20 %)", Rgb8::new(51, 51, 51)),
    ("Dark gray (35 %)", Rgb8::new(89, 89, 89)),
    ("Medium gray (50 %)", Rgb8::new(128, 128, 128)),
    ("Silver gray (70 %)", Rgb8::new(179, 179, 179)),
    ("Light gray (85 %)", Rgb8::new(217, 217, 217)),
    ("White (100 %)", Rgb8::new(255, 255, 255)),
];

pub(crate) fn draw_color_swatch_item(
    ui: &mut Ui,
    rgb: Rgb8,
    label: &str,
    selected: bool,
) -> egui::Response {
    ui.horizontal(|ui| {
        let (swatch_rect, _) = ui.allocate_exact_size(Vec2::new(14.0, 14.0), Sense::hover());
        ui.painter().rect_filled(
            swatch_rect,
            CornerRadius::same(2),
            Color32::from_rgb(rgb.r, rgb.g, rgb.b),
        );
        ui.painter().rect_stroke(
            swatch_rect,
            CornerRadius::same(2),
            Stroke::new(1.0_f32, Color32::from_gray(120)),
            StrokeKind::Middle,
        );
        ui.selectable_label(selected, label)
    })
    .inner
}

/// Renders the `Rahmenlinie:` and (when enabled) `Rahmenfarbe:` rows inside a 2-column layout Grid.
/// Returns `(changed_frame_line, optional_custom_color_command)`.
pub(crate) fn draw_frame_line_rows(
    ui: &mut Ui,
    id_prefix: &'static str,
    t: &Tokens,
    frame_line: &mut FrameLineSpec,
    custom_colors: &[(String, Rgb8)],
    unit: DisplayUnit,
) -> (bool, Option<EngineCommand>) {
    let mut changed = false;
    let mut color_cmd: Option<EngineCommand> = None;

    ui.label(RichText::new(tr!("Frame line:")).color(t.text_dim));
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut frame_line.enabled, tr!("Active"))
            .changed()
        {
            changed = true;
        }
        if frame_line.enabled
            && add_length_drag(
                ui,
                &mut frame_line.thickness_mm,
                0.1..=5.0,
                0.1,
                tr!("Width "),
                unit,
            )
            .changed()
        {
            changed = true;
        }
    });
    ui.end_row();

    if frame_line.enabled {
        ui.label(RichText::new(tr!("Frame color:")).color(t.text_dim));
        ui.horizontal(|ui| {
            let mut srgb = [frame_line.color.r, frame_line.color.g, frame_line.color.b];
            if ui
                .color_edit_button_srgb(&mut srgb)
                .on_hover_text(tr!("Pick a custom frame color"))
                .changed()
            {
                frame_line.color = Rgb8::new(srgb[0], srgb[1], srgb[2]);
                changed = true;
            }

            let cur_c = frame_line.color;
            let matched_gray = FRAME_GRAY_PRESETS
                .iter()
                .find(|(_, c)| *c == cur_c)
                .map(|(lbl, _)| tr(lbl).to_string());
            let matched_custom = custom_colors
                .iter()
                .find(|(_, c)| *c == cur_c)
                .map(|(lbl, _)| lbl.clone());
            let combo_label = matched_gray
                .clone()
                .or_else(|| matched_custom.clone())
                .unwrap_or_else(|| {
                    tr!(
                        "Custom ({hex})",
                        hex = format!("#{:02X}{:02X}{:02X}", cur_c.r, cur_c.g, cur_c.b)
                    )
                });

            egui::ComboBox::from_id_salt((id_prefix, "frame_color_combo"))
                .selected_text(combo_label)
                .width(155.0)
                .truncate()
                .show_ui(ui, |ui| {
                    ui.label(RichText::new(tr!("Gray tones:")).small().color(t.text_dim));
                    for &(lbl, gray_rgb) in FRAME_GRAY_PRESETS {
                        if draw_color_swatch_item(ui, gray_rgb, tr(lbl), cur_c == gray_rgb)
                            .clicked()
                        {
                            frame_line.color = gray_rgb;
                            changed = true;
                            ui.close_menu();
                        }
                    }
                    if !custom_colors.is_empty() {
                        ui.separator();
                        ui.label(
                            RichText::new(tr!("Custom colors:"))
                                .small()
                                .color(t.text_dim),
                        );
                        for (lbl, cust_rgb) in custom_colors {
                            if draw_color_swatch_item(ui, *cust_rgb, lbl, cur_c == *cust_rgb)
                                .clicked()
                            {
                                frame_line.color = *cust_rgb;
                                changed = true;
                                ui.close_menu();
                            }
                        }
                    }
                });

            if matched_custom.is_some() {
                if ui
                    .button(RichText::new("🗑").color(t.danger))
                    .on_hover_text(tr!("Remove this saved custom color from the list"))
                    .clicked()
                {
                    color_cmd = Some(EngineCommand::RemoveCustomFrameColor(cur_c));
                }
            } else if ui
                .add_enabled(matched_gray.is_none(), egui::Button::new("➕"))
                .on_hover_text(tr!("Add the current custom color to the list"))
                .clicked()
            {
                let name = tr!(
                    "Color {hex}",
                    hex = format!("#{:02X}{:02X}{:02X}", cur_c.r, cur_c.g, cur_c.b)
                );
                color_cmd = Some(EngineCommand::AddCustomFrameColor { name, color: cur_c });
            }
        });
        ui.end_row();
    }

    (changed, color_cmd)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LayoutTypeIcon {
    Standard,
    Template,
    GalleryWrap,
    Panorama,
    FreeComposer,
}

/// Paints a flat, frameless visual icon segment for selecting the sheet `LayoutMode` in the right dock.
pub(crate) fn draw_layout_type_tile(
    ui: &mut Ui,
    tokens: &Tokens,
    icon: LayoutTypeIcon,
    label: &str,
    active: bool,
) -> egui::Response {
    let size = Vec2::new(66.0, 54.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let bg = if resp.is_pointer_button_down_on() {
        tokens.accent.gamma_multiply(0.28)
    } else if active {
        tokens.accent.gamma_multiply(0.16)
    } else if resp.hovered() {
        tokens.hover.gamma_multiply(0.65)
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        tokens.accent
    } else if resp.hovered() {
        tokens.text
    } else {
        tokens.text_dim
    };
    let slot_fill = if active {
        tokens.accent.gamma_multiply(0.35)
    } else {
        fg.gamma_multiply(0.22)
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(5), bg);
    if active {
        p.line_segment(
            [
                Pos2::new(rect.min.x + 8.0, rect.max.y - 1.2),
                Pos2::new(rect.max.x - 8.0, rect.max.y - 1.2),
            ],
            Stroke::new(2.2_f32, tokens.accent),
        );
    }

    let icon_c = Pos2::new(rect.center().x, rect.min.y + 19.0);
    let sheet_stroke = Stroke::new(1.2_f32, fg.gamma_multiply(0.85));
    let slot_stroke = Stroke::new(1.3_f32, fg);

    match icon {
        LayoutTypeIcon::Standard => {
            let sheet = Rect::from_center_size(icon_c, Vec2::new(22.0, 26.0));
            let photo = Rect::from_center_size(icon_c, Vec2::new(14.0, 18.0));
            p.rect_stroke(
                sheet,
                CornerRadius::same(2),
                sheet_stroke,
                StrokeKind::Middle,
            );
            p.rect_filled(photo, CornerRadius::same(1), slot_fill);
            p.rect_stroke(
                photo,
                CornerRadius::same(1),
                slot_stroke,
                StrokeKind::Middle,
            );
        }
        LayoutTypeIcon::Template => {
            let sheet = Rect::from_center_size(icon_c, Vec2::new(24.0, 26.0));
            p.rect_stroke(
                sheet,
                CornerRadius::same(2),
                sheet_stroke,
                StrokeKind::Middle,
            );
            for (dx, dy) in [(-4.2_f32, -4.8_f32), (4.2, -4.8), (-4.2, 4.8), (4.2, 4.8)] {
                let cell = Rect::from_center_size(icon_c + Vec2::new(dx, dy), Vec2::new(6.4, 7.2));
                p.rect_filled(cell, CornerRadius::same(1), slot_fill);
                p.rect_stroke(cell, CornerRadius::same(1), slot_stroke, StrokeKind::Middle);
            }
        }
        LayoutTypeIcon::GalleryWrap => {
            let outer = Rect::from_center_size(icon_c, Vec2::new(24.0, 24.0));
            let center = Rect::from_center_size(icon_c, Vec2::new(13.0, 13.0));
            let top_flap = Rect::from_min_max(
                Pos2::new(center.min.x, outer.min.y),
                Pos2::new(center.max.x, center.min.y),
            );
            let bot_flap = Rect::from_min_max(
                Pos2::new(center.min.x, center.max.y),
                Pos2::new(center.max.x, outer.max.y),
            );
            let left_flap = Rect::from_min_max(
                Pos2::new(outer.min.x, center.min.y),
                Pos2::new(center.min.x, center.max.y),
            );
            let right_flap = Rect::from_min_max(
                Pos2::new(center.max.x, center.min.y),
                Pos2::new(outer.max.x, center.max.y),
            );
            for flap in [top_flap, bot_flap, left_flap, right_flap] {
                p.rect_filled(flap, CornerRadius::ZERO, fg.gamma_multiply(0.14));
                p.rect_stroke(flap, CornerRadius::ZERO, sheet_stroke, StrokeKind::Middle);
            }
            p.rect_filled(center, CornerRadius::ZERO, slot_fill);
            p.rect_stroke(center, CornerRadius::ZERO, slot_stroke, StrokeKind::Middle);
        }
        LayoutTypeIcon::Panorama => {
            let sheet = Rect::from_center_size(icon_c, Vec2::new(36.0, 15.0));
            let pano = Rect::from_center_size(icon_c, Vec2::new(30.0, 9.5));
            p.rect_stroke(
                sheet,
                CornerRadius::same(2),
                sheet_stroke,
                StrokeKind::Middle,
            );
            p.rect_filled(pano, CornerRadius::same(1), slot_fill);
            p.rect_stroke(pano, CornerRadius::same(1), slot_stroke, StrokeKind::Middle);
            // Subtle panoramic horizon peaks inside the wide frame
            p.line_segment(
                [
                    Pos2::new(pano.min.x + 3.0, pano.max.y - 2.0),
                    Pos2::new(pano.min.x + 9.5, pano.min.y + 3.0),
                ],
                sheet_stroke,
            );
            p.line_segment(
                [
                    Pos2::new(pano.min.x + 9.5, pano.min.y + 3.0),
                    Pos2::new(pano.min.x + 15.0, pano.max.y - 2.0),
                ],
                sheet_stroke,
            );
            p.line_segment(
                [
                    Pos2::new(pano.min.x + 13.5, pano.max.y - 2.5),
                    Pos2::new(pano.min.x + 20.5, pano.min.y + 2.5),
                ],
                sheet_stroke,
            );
            p.line_segment(
                [
                    Pos2::new(pano.min.x + 20.5, pano.min.y + 2.5),
                    Pos2::new(pano.max.x - 3.0, pano.max.y - 2.0),
                ],
                sheet_stroke,
            );
        }
        LayoutTypeIcon::FreeComposer => {
            let sheet = Rect::from_center_size(icon_c, Vec2::new(24.0, 26.0));
            p.rect_stroke(
                sheet,
                CornerRadius::same(2),
                sheet_stroke,
                StrokeKind::Middle,
            );
            let slot_a = Rect::from_min_size(
                Pos2::new(sheet.min.x + 3.0, sheet.min.y + 3.0),
                Vec2::new(8.0, 12.5),
            );
            let slot_b = Rect::from_min_size(
                Pos2::new(sheet.min.x + 13.0, sheet.min.y + 3.0),
                Vec2::new(8.0, 7.5),
            );
            let slot_c = Rect::from_min_size(
                Pos2::new(sheet.min.x + 3.0, sheet.min.y + 17.5),
                Vec2::new(18.0, 5.5),
            );
            for r in [slot_a, slot_b, slot_c] {
                p.rect_filled(r, CornerRadius::same(1), slot_fill);
                p.rect_stroke(r, CornerRadius::same(1), slot_stroke, StrokeKind::Middle);
            }
        }
    }

    p.text(
        Pos2::new(rect.center().x, rect.max.y - 9.0),
        egui::Align2::CENTER_CENTER,
        label,
        FontId::proportional(10.8),
        if active { tokens.text } else { fg },
    );

    resp
}

/// Paints a flat, frameless visual icon segment for selecting `Orientation` (`Hochformat` vs `Querformat`).
pub(crate) fn draw_orientation_tile(
    ui: &mut Ui,
    tokens: &Tokens,
    orientation: Orientation,
    active: bool,
) -> egui::Response {
    let size = Vec2::new(118.0, 32.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let bg = if resp.is_pointer_button_down_on() {
        tokens.accent.gamma_multiply(0.28)
    } else if active {
        tokens.accent.gamma_multiply(0.16)
    } else if resp.hovered() {
        tokens.hover.gamma_multiply(0.65)
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        tokens.accent
    } else if resp.hovered() {
        tokens.text
    } else {
        tokens.text_dim
    };
    let inner_fill = if active {
        tokens.accent.gamma_multiply(0.35)
    } else {
        fg.gamma_multiply(0.22)
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(5), bg);
    if active {
        p.line_segment(
            [
                Pos2::new(rect.min.x + 8.0, rect.max.y - 1.2),
                Pos2::new(rect.max.x - 8.0, rect.max.y - 1.2),
            ],
            Stroke::new(2.2_f32, tokens.accent),
        );
    }

    let icon_c = Pos2::new(rect.min.x + 18.0, rect.center().y);
    let sheet_stroke = Stroke::new(1.2_f32, fg.gamma_multiply(0.85));
    let inner_stroke = Stroke::new(1.2_f32, fg);

    let label = match orientation {
        Orientation::Portrait => {
            let sheet = Rect::from_center_size(icon_c, Vec2::new(13.0, 19.0));
            let photo = Rect::from_center_size(icon_c, Vec2::new(8.0, 13.0));
            p.rect_stroke(
                sheet,
                CornerRadius::same(2),
                sheet_stroke,
                StrokeKind::Middle,
            );
            p.rect_filled(photo, CornerRadius::same(1), inner_fill);
            p.rect_stroke(
                photo,
                CornerRadius::same(1),
                inner_stroke,
                StrokeKind::Middle,
            );
            tr!("Portrait")
        }
        Orientation::Landscape => {
            let sheet = Rect::from_center_size(icon_c, Vec2::new(19.0, 13.0));
            let photo = Rect::from_center_size(icon_c, Vec2::new(13.0, 8.0));
            p.rect_stroke(
                sheet,
                CornerRadius::same(2),
                sheet_stroke,
                StrokeKind::Middle,
            );
            p.rect_filled(photo, CornerRadius::same(1), inner_fill);
            p.rect_stroke(
                photo,
                CornerRadius::same(1),
                inner_stroke,
                StrokeKind::Middle,
            );
            tr!("Landscape")
        }
    };

    p.text(
        Pos2::new(rect.min.x + 34.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.5),
        if active { tokens.text } else { fg },
    );

    resp
}

/// Paints a flat, frameless visual icon segment for selecting `CenteringMode` (`Mitte`, `Horiz.`, `Vert.`, `Frei`).
pub(crate) fn draw_centering_tile(
    ui: &mut Ui,
    tokens: &Tokens,
    mode: CenteringMode,
    active: bool,
) -> egui::Response {
    let size = Vec2::new(56.5, 48.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);

    let bg = if resp.is_pointer_button_down_on() {
        tokens.accent.gamma_multiply(0.28)
    } else if active {
        tokens.accent.gamma_multiply(0.16)
    } else if resp.hovered() {
        tokens.hover.gamma_multiply(0.65)
    } else {
        Color32::TRANSPARENT
    };
    let fg = if active {
        tokens.accent
    } else if resp.hovered() {
        tokens.text
    } else {
        tokens.text_dim
    };
    let slot_fill = if active {
        tokens.accent.gamma_multiply(0.38)
    } else {
        fg.gamma_multiply(0.24)
    };

    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(5), bg);
    if active {
        p.line_segment(
            [
                Pos2::new(rect.min.x + 6.0, rect.max.y - 1.2),
                Pos2::new(rect.max.x - 6.0, rect.max.y - 1.2),
            ],
            Stroke::new(2.2_f32, tokens.accent),
        );
    }

    let icon_c = Pos2::new(rect.center().x, rect.min.y + 17.0);
    let sheet = Rect::from_center_size(icon_c, Vec2::new(20.0, 22.0));
    let sheet_stroke = Stroke::new(1.15_f32, fg.gamma_multiply(0.8));
    let axis_stroke = Stroke::new(1.0_f32, fg.gamma_multiply(0.65));
    let slot_stroke = Stroke::new(1.25_f32, fg);
    p.rect_stroke(
        sheet,
        CornerRadius::same(2),
        sheet_stroke,
        StrokeKind::Middle,
    );

    let short_lbl = match mode {
        CenteringMode::Center => {
            p.line_segment(
                [
                    Pos2::new(sheet.min.x + 2.0, icon_c.y),
                    Pos2::new(sheet.max.x - 2.0, icon_c.y),
                ],
                axis_stroke,
            );
            p.line_segment(
                [
                    Pos2::new(icon_c.x, sheet.min.y + 2.0),
                    Pos2::new(icon_c.x, sheet.max.y - 2.0),
                ],
                axis_stroke,
            );
            let photo = Rect::from_center_size(icon_c, Vec2::new(10.0, 11.0));
            p.rect_filled(photo, CornerRadius::same(1), slot_fill);
            p.rect_stroke(
                photo,
                CornerRadius::same(1),
                slot_stroke,
                StrokeKind::Middle,
            );
            tr!("Center")
        }
        CenteringMode::Horizontal => {
            // Vertical center axis + horizontally centered photo + up/down freedom arrows
            p.line_segment(
                [
                    Pos2::new(icon_c.x, sheet.min.y + 1.5),
                    Pos2::new(icon_c.x, sheet.max.y - 1.5),
                ],
                axis_stroke,
            );
            let photo = Rect::from_center_size(icon_c, Vec2::new(11.0, 8.5));
            p.rect_filled(photo, CornerRadius::same(1), slot_fill);
            p.rect_stroke(
                photo,
                CornerRadius::same(1),
                slot_stroke,
                StrokeKind::Middle,
            );
            let top_tip = Pos2::new(icon_c.x, sheet.min.y + 2.2);
            p.line_segment(
                [top_tip, Pos2::new(top_tip.x - 2.2, top_tip.y + 2.2)],
                slot_stroke,
            );
            p.line_segment(
                [top_tip, Pos2::new(top_tip.x + 2.2, top_tip.y + 2.2)],
                slot_stroke,
            );
            let bot_tip = Pos2::new(icon_c.x, sheet.max.y - 2.2);
            p.line_segment(
                [bot_tip, Pos2::new(bot_tip.x - 2.2, bot_tip.y - 2.2)],
                slot_stroke,
            );
            p.line_segment(
                [bot_tip, Pos2::new(bot_tip.x + 2.2, bot_tip.y - 2.2)],
                slot_stroke,
            );
            "Horiz."
        }
        CenteringMode::Vertical => {
            // Horizontal center axis + vertically centered photo + left/right freedom arrows
            p.line_segment(
                [
                    Pos2::new(sheet.min.x + 1.5, icon_c.y),
                    Pos2::new(sheet.max.x - 1.5, icon_c.y),
                ],
                axis_stroke,
            );
            let photo = Rect::from_center_size(icon_c, Vec2::new(8.5, 11.0));
            p.rect_filled(photo, CornerRadius::same(1), slot_fill);
            p.rect_stroke(
                photo,
                CornerRadius::same(1),
                slot_stroke,
                StrokeKind::Middle,
            );
            let l_tip = Pos2::new(sheet.min.x + 2.2, icon_c.y);
            p.line_segment(
                [l_tip, Pos2::new(l_tip.x + 2.2, l_tip.y - 2.2)],
                slot_stroke,
            );
            p.line_segment(
                [l_tip, Pos2::new(l_tip.x + 2.2, l_tip.y + 2.2)],
                slot_stroke,
            );
            let r_tip = Pos2::new(sheet.max.x - 2.2, icon_c.y);
            p.line_segment(
                [r_tip, Pos2::new(r_tip.x - 2.2, r_tip.y - 2.2)],
                slot_stroke,
            );
            p.line_segment(
                [r_tip, Pos2::new(r_tip.x - 2.2, r_tip.y + 2.2)],
                slot_stroke,
            );
            "Vert."
        }
        CenteringMode::None => {
            // Offset photo with 4 corner resize handles + 4-way move cross
            let photo_c = icon_c + Vec2::new(-1.2, -1.0);
            let photo = Rect::from_center_size(photo_c, Vec2::new(11.0, 12.0));
            p.rect_filled(photo, CornerRadius::same(1), slot_fill);
            p.rect_stroke(
                photo,
                CornerRadius::same(1),
                slot_stroke,
                StrokeKind::Middle,
            );
            for hp in [
                photo.left_top(),
                photo.right_top(),
                photo.left_bottom(),
                photo.right_bottom(),
            ] {
                p.rect_filled(
                    Rect::from_center_size(hp, Vec2::splat(2.6)),
                    CornerRadius::ZERO,
                    fg,
                );
            }
            p.line_segment(
                [
                    Pos2::new(photo_c.x - 3.2, photo_c.y),
                    Pos2::new(photo_c.x + 3.2, photo_c.y),
                ],
                slot_stroke,
            );
            p.line_segment(
                [
                    Pos2::new(photo_c.x, photo_c.y - 3.2),
                    Pos2::new(photo_c.x, photo_c.y + 3.2),
                ],
                slot_stroke,
            );
            tr!("Free")
        }
    };

    p.text(
        Pos2::new(rect.center().x, rect.max.y - 8.5),
        egui::Align2::CENTER_CENTER,
        short_lbl,
        FontId::proportional(10.5),
        if active { tokens.text } else { fg },
    );

    resp
}

impl LumaPrintApp {
    pub(crate) fn draw_layout_settings_section(&mut self, ui: &mut Ui) {
        let t = self.tokens;
        let cur_mode_lbl = self.session.doc.layout.kind_label();

        ui.horizontal(|ui| {
            ui.label(RichText::new(tr!("Layout type:")).color(t.text_dim));
            ui.label(RichText::new(cur_mode_lbl).strong().color(t.accent));
        });
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;

            let is_std = matches!(self.session.doc.layout, LayoutMode::Standard(_));
            if draw_layout_type_tile(ui, &t, LayoutTypeIcon::Standard, "Standard", is_std)
                .on_hover_text(tr!("Standard (single image with margins, image size or borderless)"))
                .clicked()
                && !is_std
            {
                self.exec(EngineCommand::SetLayoutMode(LayoutMode::Standard(
                    StandardLayoutSpec::default(),
                )));
            }

            let is_tpl = matches!(self.session.doc.layout, LayoutMode::Template(_));
            if draw_layout_type_tile(ui, &t, LayoutTypeIcon::Template, tr!("Template"), is_tpl)
                .on_hover_text(tr!("Template / grid (several images per sheet, e.g. a 2×2 contact sheet)"))
                .clicked()
                && !is_tpl
            {
                self.exec(EngineCommand::SetLayoutMode(LayoutMode::Template(
                    TemplateLayoutSpec::default(),
                )));
            }

            let is_gw = matches!(self.session.doc.layout, LayoutMode::GalleryWrap(_));
            if draw_layout_type_tile(ui, &t, LayoutTypeIcon::GalleryWrap, tr!("Gallery"), is_gw)
                .on_hover_text(tr!("Gallery wrap (canvas stretcher frame with mirrored/stretched edges)"))
                .clicked()
                && !is_gw
            {
                self.exec(EngineCommand::SetLayoutMode(LayoutMode::GalleryWrap(
                    GalleryWrapSpec::default(),
                )));
            }

            let is_pano = matches!(self.session.doc.layout, LayoutMode::Panorama(_));
            if draw_layout_type_tile(ui, &t, LayoutTypeIcon::Panorama, "Panorama", is_pano)
                .on_hover_text(tr!("Panorama (roll paper / free banner length)"))
                .clicked()
                && !is_pano
            {
                self.exec(EngineCommand::SetLayoutMode(LayoutMode::Panorama(
                    Default::default(),
                )));
            }

            let is_free = matches!(self.session.doc.layout, LayoutMode::FreeComposer(_));
            if draw_layout_type_tile(ui, &t, LayoutTypeIcon::FreeComposer, tr!("Gang"), is_free)
                .on_hover_text(tr!("Gang sheet / auto nesting (pack several images in their own sizes onto one sheet to save space)"))
                .clicked()
                && !is_free
            {
                self.exec(EngineCommand::SetLayoutMode(LayoutMode::FreeComposer(
                    Default::default(),
                )));
            }
        });
        ui.add_space(6.0);

        if self.session.doc.page_count() > 1 {
            ui.add_space(4.0);
            if ui
                .button(tr!(
                    "🔁 Apply this sheet's layout to all {count} sheets",
                    count = self.session.doc.page_count()
                ))
                .on_hover_text(tr!(
                    "Applies the current sheet's layout to all other sheets in the print job"
                ))
                .clicked()
            {
                self.exec(EngineCommand::ApplyLayoutToAllPages);
            }
        }

        ui.add_space(6.0);
        let layout_clone = self.session.doc.layout.clone();
        match layout_clone {
            LayoutMode::Standard(mut std_spec) => {
                let mut changed = false;

                // Determine active image aspect ratio & whether proportional margin coupling applies
                let active_img = self
                    .session
                    .doc
                    .slot_assignments
                    .first()
                    .copied()
                    .flatten()
                    .and_then(|id| self.session.doc.images.iter().find(|img| img.id == id));
                let active_aspect = active_img.map(effective_cropped_aspect);
                let active_original = active_img.and_then(SourceImageEntry::original_size_mm);
                let fill_active = active_img.map(|img| img.crop.fill_slot).unwrap_or(false)
                    || (self.session.doc.printer.borderless && std_spec.fit_to_scale);
                let proportional_margins =
                    !fill_active && std_spec.keep_aspect_ratio && active_aspect.is_some();

                let paper_size_mm = self
                    .cached_solved
                    .as_ref()
                    .map(|s| s.paper_size_mm)
                    .unwrap_or(SizeMm {
                        width_mm: 210.0,
                        height_mm: 297.0,
                    });
                let cur_draw_rect = self
                    .cached_solved
                    .as_ref()
                    .and_then(|s| s.slots.first().map(|sl| sl.image_draw_rect_mm));

                // When an image is placed in proportional Fit mode under SizingCriterion::Margin,
                // display the actual resulting image margins in the spinboxes so they always match
                // the live image edges on the Bogen.
                if std_spec.criterion == SizingCriterion::Margin
                    && proportional_margins
                    && let Some(cur_r) = cur_draw_rect
                {
                    std_spec.margins_mm.left_mm = (cur_r.x_mm * 10.0).round() / 10.0;
                    std_spec.margins_mm.top_mm = (cur_r.y_mm * 10.0).round() / 10.0;
                    std_spec.margins_mm.right_mm =
                        (((paper_size_mm.width_mm - cur_r.right_mm()).max(0.0)) * 10.0).round()
                            / 10.0;
                    std_spec.margins_mm.bottom_mm =
                        (((paper_size_mm.height_mm - cur_r.bottom_mm()).max(0.0)) * 10.0).round()
                            / 10.0;
                }

                egui::Grid::new("grid_layout_standard")
                    .num_columns(2)
                    .spacing([14.0, 10.0])
                    .min_col_width(130.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(tr!("Orientation:")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if draw_orientation_tile(
                                ui,
                                &t,
                                Orientation::Portrait,
                                std_spec.orientation == Orientation::Portrait,
                            )
                            .on_hover_text(tr!("Portrait"))
                            .clicked()
                                && std_spec.orientation != Orientation::Portrait
                            {
                                std_spec.orientation = Orientation::Portrait;
                                changed = true;
                            }
                            if draw_orientation_tile(
                                ui,
                                &t,
                                Orientation::Landscape,
                                std_spec.orientation == Orientation::Landscape,
                            )
                            .on_hover_text(tr!("Landscape"))
                            .clicked()
                                && std_spec.orientation != Orientation::Landscape
                            {
                                std_spec.orientation = Orientation::Landscape;
                                changed = true;
                            }
                        });
                        ui.end_row();

                        if self.session.doc.printer.borderless {
                            ui.label(RichText::new(tr!("Borderless expansion:")).color(t.text_dim));
                            ui.horizontal(|ui| {
                                for (lvl, lbl) in [
                                    (BorderlessExpandLevel::None, tr!("Off")),
                                    (BorderlessExpandLevel::Min, "Min"),
                                    (BorderlessExpandLevel::Standard, "Std"),
                                    (BorderlessExpandLevel::Max, "Max"),
                                ] {
                                    if ui
                                        .selectable_value(&mut std_spec.borderless_expand, lvl, lbl)
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                            ui.end_row();

                            ui.label(RichText::new(tr!("Scaling:")).color(t.text_dim));
                            if ui
                                .checkbox(&mut std_spec.fit_to_scale, tr!("Fit to paper"))
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();
                        }

                        ui.label(RichText::new(tr!("Centering:")).color(t.text_dim));
                        // Vertical wrapper: a grid cell cannot take add_space directly; the gap keeps the
                        // tiles from touching the size buttons below.
                        ui.vertical(|ui| {
                            ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            for c in [
                                CenteringMode::Center,
                                CenteringMode::Horizontal,
                                CenteringMode::Vertical,
                                CenteringMode::None,
                            ] {
                                let is_sel = std_spec.centering == c;
                                if draw_centering_tile(ui, &t, c, is_sel)
                                    .on_hover_text(c.label())
                                    .clicked()
                                    && !is_sel
                                {
                                    std_spec.centering = c;
                                    if let Some(cur_r) = cur_draw_rect {
                                        let pw = paper_size_mm.width_mm;
                                        let ph = paper_size_mm.height_mm;
                                        std_spec.manual_rect_mm = cur_r;
                                        if c == CenteringMode::Center
                                            || c == CenteringMode::Horizontal
                                        {
                                            let mx = ((pw - cur_r.width_mm).max(0.0)) * 0.5;
                                            std_spec.margins_mm.left_mm = mx;
                                            std_spec.margins_mm.right_mm = mx;
                                        } else {
                                            std_spec.margins_mm.left_mm = cur_r.x_mm;
                                            std_spec.margins_mm.right_mm =
                                                (pw - cur_r.right_mm()).max(0.0);
                                        }
                                        if c == CenteringMode::Center
                                            || c == CenteringMode::Vertical
                                        {
                                            let my = ((ph - cur_r.height_mm).max(0.0)) * 0.5;
                                            std_spec.margins_mm.top_mm = my;
                                            std_spec.margins_mm.bottom_mm = my;
                                        } else {
                                            std_spec.margins_mm.top_mm = cur_r.y_mm;
                                            std_spec.margins_mm.bottom_mm =
                                                (ph - cur_r.bottom_mm()).max(0.0);
                                        }
                                    }
                                    changed = true;
                                }
                            }
                        });
                            ui.add_space(6.0);
                        });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Size:")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            let prev_crit = std_spec.criterion;
                            let crit_changed = ui
                                .selectable_value(
                                    &mut std_spec.criterion,
                                    SizingCriterion::Margin,
                                    tr!("Margins"),
                                )
                                .changed()
                                || ui
                                    .selectable_value(
                                        &mut std_spec.criterion,
                                        SizingCriterion::ImageSize,
                                        tr!("Image size"),
                                    )
                                    .changed()
                                || ui
                                    .selectable_value(
                                        &mut std_spec.criterion,
                                        SizingCriterion::Frame,
                                        tr!("Frame"),
                                    )
                                    .on_hover_text(tr!(
                                        "Fixed frame size: the frame stays exact while the image fits or fills inside (Shift+drag to pan)"
                                    ))
                                    .changed();
                            if crit_changed {
                                // Seamless conversion between Margins and ImageSize/Frame so the
                                // image never jumps when toggling between modes.
                                if let Some(cur_r) = cur_draw_rect {
                                    let pw = paper_size_mm.width_mm;
                                    let ph = paper_size_mm.height_mm;
                                    if prev_crit == SizingCriterion::Margin
                                        && matches!(
                                            std_spec.criterion,
                                            SizingCriterion::ImageSize | SizingCriterion::Frame
                                        )
                                    {
                                        std_spec.manual_rect_mm = RectMm::new(
                                            (cur_r.x_mm * 10.0).round() / 10.0,
                                            (cur_r.y_mm * 10.0).round() / 10.0,
                                            (cur_r.width_mm * 10.0).round() / 10.0,
                                            (cur_r.height_mm * 10.0).round() / 10.0,
                                        );
                                    } else if matches!(
                                        prev_crit,
                                        SizingCriterion::ImageSize | SizingCriterion::Frame
                                    ) && std_spec.criterion == SizingCriterion::Margin
                                    {
                                        std_spec.margins_mm.left_mm =
                                            (cur_r.x_mm * 10.0).round() / 10.0;
                                        std_spec.margins_mm.top_mm =
                                            (cur_r.y_mm * 10.0).round() / 10.0;
                                        std_spec.margins_mm.right_mm =
                                            (((pw - cur_r.right_mm()).max(0.0)) * 10.0).round()
                                                / 10.0;
                                        std_spec.margins_mm.bottom_mm =
                                            (((ph - cur_r.bottom_mm()).max(0.0)) * 10.0).round()
                                                / 10.0;
                                    }
                                }
                                changed = true;
                            }
                            if let Some((orig, dpi)) = active_original
                                && ui
                                    .button("Original")
                                    .on_hover_text(tr!(
                                        "Original size from the image file: {width} × {height} mm at {dpi} dpi",
                                        width = fmt_mm(orig.width_mm),
                                        height = fmt_mm(orig.height_mm),
                                        dpi = format!("{dpi:.0}")
                                    ))
                                    .clicked()
                            {
                                std_spec.criterion = SizingCriterion::ImageSize;
                                std_spec.manual_rect_mm.width_mm = orig.width_mm;
                                std_spec.manual_rect_mm.height_mm = orig.height_mm;
                                changed = true;
                            }
                        });
                        ui.end_row();

                        let unit = self.session.doc.display_unit;
                        if std_spec.criterion == SizingCriterion::Margin {
                            ui.label(RichText::new(tr!("Top / bottom:")).color(t.text_dim));
                            ui.horizontal(|ui| {
                                let top_changed = add_length_drag(
                                    ui,
                                    &mut std_spec.margins_mm.top_mm,
                                    0.0..=800.0,
                                    0.5,
                                    "",
                                    unit,
                                )
                                .changed();
                                ui.label("×");
                                let bottom_changed = add_length_drag(
                                    ui,
                                    &mut std_spec.margins_mm.bottom_mm,
                                    0.0..=800.0,
                                    0.5,
                                    "",
                                    unit,
                                )
                                .changed();
                                if top_changed {
                                    if proportional_margins && let Some(aspect) = active_aspect {
                                        std_spec.margins_mm = adjust_margins_for_aspect(
                                            std_spec.margins_mm,
                                            paper_size_mm,
                                            aspect,
                                            0,
                                        );
                                    }
                                    changed = true;
                                } else if bottom_changed {
                                    if proportional_margins && let Some(aspect) = active_aspect {
                                        std_spec.margins_mm = adjust_margins_for_aspect(
                                            std_spec.margins_mm,
                                            paper_size_mm,
                                            aspect,
                                            1,
                                        );
                                    }
                                    changed = true;
                                }
                            });
                            ui.end_row();

                            ui.label(RichText::new(tr!("Left / right:")).color(t.text_dim));
                            ui.horizontal(|ui| {
                                let left_changed = add_length_drag(
                                    ui,
                                    &mut std_spec.margins_mm.left_mm,
                                    0.0..=800.0,
                                    0.5,
                                    "",
                                    unit,
                                )
                                .changed();
                                ui.label("×");
                                let right_changed = add_length_drag(
                                    ui,
                                    &mut std_spec.margins_mm.right_mm,
                                    0.0..=800.0,
                                    0.5,
                                    "",
                                    unit,
                                )
                                .changed();
                                if left_changed {
                                    if proportional_margins && let Some(aspect) = active_aspect {
                                        std_spec.margins_mm = adjust_margins_for_aspect(
                                            std_spec.margins_mm,
                                            paper_size_mm,
                                            aspect,
                                            2,
                                        );
                                    }
                                    changed = true;
                                } else if right_changed {
                                    if proportional_margins && let Some(aspect) = active_aspect {
                                        std_spec.margins_mm = adjust_margins_for_aspect(
                                            std_spec.margins_mm,
                                            paper_size_mm,
                                            aspect,
                                            3,
                                        );
                                    }
                                    changed = true;
                                }
                            });
                            ui.end_row();
                        } else {
                            if std_spec.criterion == SizingCriterion::Frame {
                                let frame_sz = SizeMm {
                                    width_mm: std_spec.manual_rect_mm.width_mm,
                                    height_mm: std_spec.manual_rect_mm.height_mm,
                                };
                                let matched_lbl = match_photo_size_preset_label(frame_sz, unit);
                                let preset_text = matched_lbl
                                    .map(|lbl| tr(lbl).to_string())
                                    .unwrap_or_else(|| {
                                        format_size_in_unit(
                                            frame_sz.width_mm,
                                            frame_sz.height_mm,
                                            unit,
                                        )
                                    });
                                ui.label(RichText::new(tr!("Format:")).color(t.text_dim));
                                egui::ComboBox::from_id_salt("std_frame_preset_combo")
                                    .selected_text(preset_text)
                                    .width(220.0)
                                    .truncate()
                                    .show_ui(ui, |ui| {
                                        for (group_idx, group) in
                                            photo_size_preset_groups(unit).into_iter().enumerate()
                                        {
                                            if group_idx > 0 {
                                                ui.separator();
                                            }
                                            for &(lbl, preset_sz) in group {
                                                let is_match = matched_lbl == Some(lbl);
                                                if ui
                                                    .selectable_label(is_match, tr(lbl))
                                                    .clicked()
                                                {
                                                    let is_landscape_frame = std_spec
                                                        .manual_rect_mm
                                                        .width_mm
                                                        > std_spec.manual_rect_mm.height_mm;
                                                    let (w, h) = if is_landscape_frame
                                                        && preset_sz.height_mm > preset_sz.width_mm
                                                    {
                                                        (preset_sz.height_mm, preset_sz.width_mm)
                                                    } else {
                                                        (preset_sz.width_mm, preset_sz.height_mm)
                                                    };
                                                    std_spec.manual_rect_mm.width_mm = w;
                                                    std_spec.manual_rect_mm.height_mm = h;
                                                    changed = true;
                                                }
                                            }
                                        }
                                    });
                                ui.end_row();
                            }

                            let link_aspect = std_spec.criterion == SizingCriterion::ImageSize
                                && std_spec.keep_aspect_ratio;
                            ui.label(RichText::new(tr!("Width / height:")).color(t.text_dim));
                            ui.horizontal(|ui| {
                                let w_changed = add_length_drag(
                                    ui,
                                    &mut std_spec.manual_rect_mm.width_mm,
                                    10.0..=600.0,
                                    1.0,
                                    "",
                                    unit,
                                )
                                .changed();
                                ui.label("×");
                                let h_changed = add_length_drag(
                                    ui,
                                    &mut std_spec.manual_rect_mm.height_mm,
                                    10.0..=800.0,
                                    1.0,
                                    "",
                                    unit,
                                )
                                .changed();
                                if w_changed {
                                    if link_aspect && let Some(aspect) = active_aspect {
                                        std_spec.manual_rect_mm.height_mm =
                                            ((std_spec.manual_rect_mm.width_mm / aspect) * 10.0)
                                                .round()
                                                / 10.0;
                                    }
                                    changed = true;
                                } else if h_changed {
                                    if link_aspect && let Some(aspect) = active_aspect {
                                        std_spec.manual_rect_mm.width_mm =
                                            ((std_spec.manual_rect_mm.height_mm * aspect) * 10.0)
                                                .round()
                                                / 10.0;
                                    }
                                    changed = true;
                                }
                            });
                            ui.end_row();

                            if std_spec.centering != CenteringMode::Center {
                                ui.label(RichText::new(tr!("Position (L / T):")).color(t.text_dim));
                                ui.horizontal(|ui| {
                                    let can_x = matches!(
                                        std_spec.centering,
                                        CenteringMode::None | CenteringMode::Vertical
                                    );
                                    let can_y = matches!(
                                        std_spec.centering,
                                        CenteringMode::None | CenteringMode::Horizontal
                                    );
                                    if add_length_drag_enabled(
                                        ui,
                                        can_x,
                                        &mut std_spec.manual_rect_mm.x_mm,
                                        0.0..=800.0,
                                        0.5,
                                        "",
                                        unit,
                                    )
                                    .on_hover_text(tr!("Distance from the left paper edge"))
                                    .changed()
                                    {
                                        changed = true;
                                    }
                                    ui.label("×");
                                    if add_length_drag_enabled(
                                        ui,
                                        can_y,
                                        &mut std_spec.manual_rect_mm.y_mm,
                                        0.0..=800.0,
                                        0.5,
                                        "",
                                        unit,
                                    )
                                    .on_hover_text(tr!("Distance from the top paper edge"))
                                    .changed()
                                    {
                                        changed = true;
                                    }
                                });
                                ui.end_row();
                            }
                        }

                        if std_spec.criterion != SizingCriterion::Frame {
                            ui.label(RichText::new(tr!("Proportions:")).color(t.text_dim));
                            if ui
                                .checkbox(&mut std_spec.keep_aspect_ratio, tr!("Lock aspect ratio"))
                                .changed()
                            {
                                changed = true;
                            }
                            ui.end_row();
                        }

                        let (fl_changed, fl_cmd) = draw_frame_line_rows(
                            ui,
                            "std",
                            &t,
                            &mut std_spec.frame_line,
                            &self.session.doc.user_backup.custom_frame_colors,
                            unit,
                        );
                        if fl_changed {
                            changed = true;
                        }
                        if let Some(cmd) = fl_cmd {
                            self.exec(cmd);
                        }
                    });

                if changed {
                    self.exec(EngineCommand::SetLayoutMode(LayoutMode::Standard(std_spec)));
                }
            }

            LayoutMode::GalleryWrap(mut gw) => {
                let mut changed = false;
                let unit = self.session.doc.display_unit;
                let req = gw.required_paper_size_mm();
                egui::Grid::new("grid_layout_gw")
                    .num_columns(2)
                    .spacing([14.0, 10.0])
                    .min_col_width(130.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(tr!("Required paper:")).color(t.text_dim));
                        ui.label(
                            RichText::new(format_size_in_unit(req.width_mm, req.height_mm, unit))
                                .color(t.accent)
                                .strong(),
                        );
                        ui.end_row();

                        ui.label(RichText::new(tr!("Canvas (W × H):")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            if add_length_drag(
                                ui,
                                &mut gw.canvas_size_mm.width_mm,
                                50.0..=500.0,
                                1.0,
                                "",
                                unit,
                            )
                            .changed()
                                || add_length_drag(
                                    ui,
                                    &mut gw.canvas_size_mm.height_mm,
                                    50.0..=700.0,
                                    1.0,
                                    "",
                                    unit,
                                )
                                .changed()
                            {
                                changed = true;
                            }
                        });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Stretcher depth:")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            if add_length_drag(ui, &mut gw.thickness_mm, 5.0..=60.0, 0.5, "", unit)
                                .changed()
                            {
                                changed = true;
                            }
                            ui.label(tr!("+ back:"));
                            if add_length_drag(
                                ui,
                                &mut gw.back_extension_mm,
                                0.0..=12.7,
                                0.1,
                                "",
                                unit,
                            )
                            .changed()
                            {
                                changed = true;
                            }
                        });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Edge effect:")).color(t.text_dim));
                        egui::ComboBox::from_id_salt("gw_effect_combo")
                            .selected_text(gw.effect.label())
                            .width(245.0)
                            .show_ui(ui, |ui| {
                                for eff in [
                                    GalleryWrapEffect::None,
                                    GalleryWrapEffect::SolidColor(Rgb8::new(30, 30, 30)),
                                    GalleryWrapEffect::MirrorImage,
                                    GalleryWrapEffect::MirrorShaded { blur_percent: 40 },
                                    GalleryWrapEffect::WrapImage,
                                    GalleryWrapEffect::WrapShaded { blur_percent: 40 },
                                ] {
                                    if ui
                                        .selectable_value(&mut gw.effect, eff, eff.label())
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Cut marks:")).color(t.text_dim));
                        if ui
                            .checkbox(&mut gw.cut_marks, tr!("Print corner fold marks"))
                            .changed()
                        {
                            changed = true;
                        }
                        ui.end_row();
                    });
                if changed {
                    self.exec(EngineCommand::SetGalleryWrap(gw));
                }
            }

            LayoutMode::Template(mut tpl_spec) => {
                let mut changed = false;
                let mut custom_color_cmd: Option<EngineCommand> = None;
                let custom_colors = self.session.doc.user_backup.custom_frame_colors.clone();
                let all_tpls = builtin_templates();
                let current_tpl_label = self
                    .session
                    .doc
                    .user_backup
                    .custom_templates
                    .iter()
                    .chain(all_tpls.iter())
                    .find(|tpl| tpl.id == tpl_spec.template_id)
                    .map(|tpl| {
                        let count = if !tpl.fixed_slots_mm.is_empty() {
                            tpl.fixed_slots_mm.len()
                        } else {
                            tpl.normalized_slots.len()
                        };
                        tr!("{name} ({count} slots)", name = tpl.name, count = count)
                    })
                    .unwrap_or_else(|| tpl_spec.template_id.clone());
                let short_tpl_label = truncate_combo_label(&current_tpl_label, 28);

                egui::Grid::new("grid_layout_template")
                    .num_columns(2)
                    .spacing([14.0, 10.0])
                    .min_col_width(130.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(tr!("Template:")).color(t.text_dim));
                        let combo_resp = egui::ComboBox::from_id_salt("tpl_selector")
                            .selected_text(short_tpl_label)
                            .width(245.0)
                            .truncate()
                            .show_ui(ui, |ui| {
                                for tpl in self
                                    .session
                                    .doc
                                    .user_backup
                                    .custom_templates
                                    .iter()
                                    .chain(all_tpls.iter())
                                {
                                    let count = if !tpl.fixed_slots_mm.is_empty() {
                                        tpl.fixed_slots_mm.len()
                                    } else {
                                        tpl.normalized_slots.len()
                                    };
                                    let lbl = tr!(
                                        "{name} ({count} slots)",
                                        name = tpl.name,
                                        count = count
                                    );
                                    if ui
                                        .selectable_value(
                                            &mut tpl_spec.template_id,
                                            tpl.id.clone(),
                                            lbl,
                                        )
                                        .changed()
                                    {
                                        tpl_spec.cut_marks = tpl.cut_marks;
                                        tpl_spec.caption_mode = tpl.caption_mode;
                                        changed = true;
                                    }
                                }
                            });
                        combo_resp.response.on_hover_text(&current_tpl_label);
                        ui.end_row();

                        ui.label(RichText::new(tr!("Orientation:")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if draw_orientation_tile(
                                ui,
                                &t,
                                Orientation::Portrait,
                                tpl_spec.orientation == Orientation::Portrait,
                            )
                            .on_hover_text(tr!("Portrait"))
                            .clicked()
                                && tpl_spec.orientation != Orientation::Portrait
                            {
                                tpl_spec.orientation = Orientation::Portrait;
                                changed = true;
                            }
                            if draw_orientation_tile(
                                ui,
                                &t,
                                Orientation::Landscape,
                                tpl_spec.orientation == Orientation::Landscape,
                            )
                            .on_hover_text(tr!("Landscape"))
                            .clicked()
                                && tpl_spec.orientation != Orientation::Landscape
                            {
                                tpl_spec.orientation = Orientation::Landscape;
                                changed = true;
                            }
                        });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Fit:")).color(t.text_dim));
                        if ui
                            .checkbox(&mut tpl_spec.show_full_images, tr!("Show entire images"))
                            .changed()
                        {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label(RichText::new(tr!("Cut marks:")).color(t.text_dim));
                        if ui
                            .checkbox(&mut tpl_spec.cut_marks, tr!("✂ Corner cut marks at slots"))
                            .changed()
                        {
                            changed = true;
                        }
                        ui.end_row();

                        let (fl_changed, fl_cmd) = draw_frame_line_rows(
                            ui,
                            "tpl",
                            &t,
                            &mut tpl_spec.frame_line,
                            &custom_colors,
                            self.session.doc.display_unit,
                        );
                        if fl_changed {
                            changed = true;
                        }
                        if fl_cmd.is_some() {
                            custom_color_cmd = fl_cmd;
                        }

                        ui.label(RichText::new(tr!("Caption:")).color(t.text_dim));
                        egui::ComboBox::from_id_salt("tpl_caption_mode_combo")
                            .selected_text(tpl_spec.caption_mode.label())
                            .width(245.0)
                            .truncate()
                            .show_ui(ui, |ui| {
                                for cm in SlotCaptionMode::ALL {
                                    if ui
                                        .selectable_value(
                                            &mut tpl_spec.caption_mode,
                                            cm,
                                            cm.label(),
                                        )
                                        .changed()
                                    {
                                        changed = true;
                                    }
                                }
                            });
                        ui.end_row();
                    });

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .button(RichText::new(tr!("📐 Template studio (new…)")).strong())
                        .on_hover_text(
                            tr!("Opens the two-step template studio (1. grid & bento wizard -> 2. free slot editor with millimeter input)"),
                        )
                        .clicked()
                    {
                        self.template_studio = TemplateStudioState {
                            orientation: tpl_spec.orientation,
                            cut_marks: tpl_spec.cut_marks,
                            caption_mode: tpl_spec.caption_mode,
                            name: tr!(
                                "Studio template #{number}",
                                number = self.session.doc.user_backup.custom_templates.len() + 1
                            ),
                            ..TemplateStudioState::default()
                        };
                        self.show_template_builder_modal = true;
                    }

                    if ui
                        .button(tr!("✎ Edit current…"))
                        .on_hover_text(
                            tr!("Loads the selected template directly into the free millimeter slot editor of the template studio"),
                        )
                        .clicked()
                    {
                        self.open_current_template_in_free_studio(&tpl_spec);
                    }
                });

                if changed {
                    self.exec(EngineCommand::SetLayoutMode(LayoutMode::Template(tpl_spec)));
                }
                if let Some(cmd) = custom_color_cmd {
                    self.exec(cmd);
                }
            }

            LayoutMode::Panorama(mut pano) => {
                let mut changed = false;
                let unit = self.session.doc.display_unit;
                egui::Grid::new("grid_layout_pano")
                    .num_columns(2)
                    .spacing([14.0, 10.0])
                    .min_col_width(130.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(tr!("Roll width:")).color(t.text_dim));
                        let mut display_w = unit.from_mm(pano.print_width_mm);
                        let min_w = unit.from_mm(89.0);
                        let max_w = unit.from_mm(431.8);
                        if ui
                            .add(
                                locale_slider(&mut display_w, min_w..=max_w)
                                    .suffix(unit_suffix(unit)),
                            )
                            .changed()
                        {
                            pano.print_width_mm = unit.to_mm(display_w).clamp(89.0, 431.8);
                            changed = true;
                        }
                        ui.end_row();
                    });
                if changed {
                    self.exec(EngineCommand::SetLayoutMode(LayoutMode::Panorama(pano)));
                }
            }

            LayoutMode::FreeComposer(mut comp) => {
                let mut changed = false;
                let unit = self.session.doc.display_unit;
                let mut size_cmd: Option<EngineCommand> = None;
                let mut custom_color_cmd: Option<EngineCommand> = None;
                let custom_colors = self.session.doc.user_backup.custom_frame_colors.clone();

                let active_page = self.session.doc.active_page_index;
                let active_slot = self.session.doc.active_slot_index;
                let selected_slot_idx: Option<usize> =
                    self.slot_selected.then_some(active_slot).filter(|&si| {
                        self.session
                            .doc
                            .slot_assignments
                            .get(si)
                            .copied()
                            .flatten()
                            .is_some()
                    });
                let assigned_slot_id = selected_slot_idx
                    .and_then(|si| self.session.doc.slot_assignments.get(si).copied().flatten());
                let target_img = assigned_slot_id
                    .and_then(|id| self.session.doc.images.iter().find(|i| i.id == id))
                    .or_else(|| {
                        self.session
                            .doc
                            .images
                            .get(self.session.doc.active_image_index)
                    })
                    .cloned();
                let mut cur_size =
                    if let (Some(si), Some(img)) = (selected_slot_idx, target_img.as_ref()) {
                        comp.effective_slot_size_mm(si, img)
                    } else {
                        comp.default_size_mm
                    };
                let img_aspect = target_img
                    .as_ref()
                    .map(effective_cropped_aspect)
                    .unwrap_or(cur_size.width_mm / cur_size.height_mm.max(1.0))
                    .max(0.05);
                let matched_preset_lbl = match_photo_size_preset_label(cur_size, unit);
                let preset_lbl = matched_preset_lbl
                    .map(|lbl| tr(lbl).to_string())
                    .unwrap_or_else(|| {
                        tr!(
                            "Custom ({width} × {height} mm)",
                            width = format!("{:.0}", cur_size.width_mm),
                            height = format!("{:.0}", cur_size.height_mm)
                        )
                    });

                egui::Grid::new("grid_layout_composer")
                    .num_columns(2)
                    .spacing([14.0, 10.0])
                    .min_col_width(130.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(tr!("Orientation:")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;
                            if draw_orientation_tile(
                                ui,
                                &t,
                                Orientation::Portrait,
                                comp.orientation == Orientation::Portrait,
                            )
                            .on_hover_text(tr!("Portrait"))
                            .clicked()
                                && comp.orientation != Orientation::Portrait
                            {
                                comp.orientation = Orientation::Portrait;
                                changed = true;
                            }
                            if draw_orientation_tile(
                                ui,
                                &t,
                                Orientation::Landscape,
                                comp.orientation == Orientation::Landscape,
                            )
                            .on_hover_text(tr!("Landscape"))
                            .clicked()
                                && comp.orientation != Orientation::Landscape
                            {
                                comp.orientation = Orientation::Landscape;
                                changed = true;
                            }
                        });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Margin / gap:")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            if add_length_drag(
                                ui,
                                &mut comp.page_margin_mm,
                                0.0..=50.0,
                                0.5,
                                tr!("Margin "),
                                unit,
                            )
                            .on_hover_text(tr!("Minimum margin of the gang sheet"))
                            .changed()
                            {
                                changed = true;
                            }
                            if add_length_drag(
                                ui,
                                &mut comp.nest_gap_mm,
                                0.0..=30.0,
                                0.5,
                                tr!("Gap "),
                                unit,
                            )
                            .on_hover_text(tr!("Cutting gap between the nested images"))
                            .changed()
                            {
                                changed = true;
                            }
                        });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Auto nesting:")).color(t.text_dim));
                        if ui
                            .checkbox(&mut comp.allow_rotation_in_nest, tr!("Allow 90° rotation"))
                            .on_hover_text(
                                tr!("Automatically rotates images by 90° when needed to fit more photos onto the sheet"),
                            )
                            .changed()
                        {
                            changed = true;
                        }
                        ui.end_row();

                        ui.label(RichText::new(tr!("Cut marks:")).color(t.text_dim));
                        if ui
                            .checkbox(&mut comp.cut_marks, tr!("✂ Corner cut marks at images"))
                            .changed()
                        {
                            changed = true;
                        }
                        ui.end_row();

                        let (fl_changed, fl_cmd) = draw_frame_line_rows(
                            ui,
                            "comp",
                            &t,
                            &mut comp.frame_line,
                            &custom_colors,
                            unit,
                        );
                        if fl_changed {
                            changed = true;
                        }
                        if fl_cmd.is_some() {
                            custom_color_cmd = fl_cmd;
                        }

                        let size_row_lbl = if let Some(si) = selected_slot_idx {
                            tr!("Image size (#{slot}):", slot = si + 1)
                        } else {
                            String::from(tr!("Size (next):"))
                        };
                        ui.label(RichText::new(size_row_lbl).color(t.text_dim));
                        egui::ComboBox::from_id_salt("comp_size_preset_combo")
                            .selected_text(preset_lbl)
                            .width(245.0)
                            .truncate()
                            .show_ui(ui, |ui| {
                                for (group_idx, group) in
                                    photo_size_preset_groups(unit).into_iter().enumerate()
                                {
                                    if group_idx > 0 {
                                        ui.separator();
                                    }
                                    for &(lbl, preset_sz) in group {
                                        let is_match = matched_preset_lbl == Some(lbl);
                                        if ui.selectable_label(is_match, tr(lbl)).clicked() {
                                            if let Some(si) = selected_slot_idx {
                                                size_cmd =
                                                    Some(EngineCommand::SetComposerSlotSize {
                                                        page_index: active_page,
                                                        slot_index: Some(si),
                                                        size_mm: preset_sz,
                                                        orient_to_image: true,
                                                    });
                                            } else {
                                                comp.default_size_mm = preset_sz;
                                                changed = true;
                                            }
                                        }
                                    }
                                }
                            });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Width / height:")).color(t.text_dim));
                        ui.horizontal(|ui| {
                            let w_changed = add_length_drag(
                                ui,
                                &mut cur_size.width_mm,
                                10.0..=800.0,
                                0.5,
                                "",
                                unit,
                            )
                            .changed();
                            ui.label("×");
                            let h_changed = add_length_drag(
                                ui,
                                &mut cur_size.height_mm,
                                10.0..=800.0,
                                0.5,
                                "",
                                unit,
                            )
                            .changed();
                            if ui
                                .button("⇄")
                                .on_hover_text(tr!("Swap width and height"))
                                .clicked()
                            {
                                std::mem::swap(&mut cur_size.width_mm, &mut cur_size.height_mm);
                                if let Some(si) = selected_slot_idx {
                                    size_cmd = Some(EngineCommand::SetComposerSlotSize {
                                        page_index: active_page,
                                        slot_index: Some(si),
                                        size_mm: cur_size,
                                        orient_to_image: false,
                                    });
                                } else {
                                    comp.default_size_mm = cur_size;
                                    changed = true;
                                }
                            } else if w_changed {
                                if comp.keep_aspect_ratio {
                                    cur_size.height_mm =
                                        (cur_size.width_mm / img_aspect).clamp(10.0, 800.0);
                                }
                                if let Some(si) = selected_slot_idx {
                                    size_cmd = Some(EngineCommand::SetComposerSlotSize {
                                        page_index: active_page,
                                        slot_index: Some(si),
                                        size_mm: cur_size,
                                        orient_to_image: false,
                                    });
                                } else {
                                    comp.default_size_mm = cur_size;
                                    changed = true;
                                }
                            } else if h_changed {
                                if comp.keep_aspect_ratio {
                                    cur_size.width_mm =
                                        (cur_size.height_mm * img_aspect).clamp(10.0, 800.0);
                                }
                                if let Some(si) = selected_slot_idx {
                                    size_cmd = Some(EngineCommand::SetComposerSlotSize {
                                        page_index: active_page,
                                        slot_index: Some(si),
                                        size_mm: cur_size,
                                        orient_to_image: false,
                                    });
                                } else {
                                    comp.default_size_mm = cur_size;
                                    changed = true;
                                }
                            }
                        });
                        ui.end_row();

                        ui.label(RichText::new(tr!("Proportions:")).color(t.text_dim));
                        if ui
                            .checkbox(&mut comp.keep_aspect_ratio, tr!("Lock aspect ratio"))
                            .changed()
                        {
                            changed = true;
                        }
                        ui.end_row();
                    });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui
                        .button(tr!("📏 Apply size to all images"))
                        .on_hover_text(
                            tr!("Applies the chosen image size to all placed images on the gang sheet"),
                        )
                        .clicked()
                    {
                        size_cmd = Some(EngineCommand::SetComposerSlotSize {
                            page_index: active_page,
                            slot_index: None,
                            size_mm: cur_size,
                            orient_to_image: true,
                        });
                    }
                    if self.session.doc.images.len() > 1
                        && ui
                            .button(tr!("📦 Pack all"))
                            .on_hover_text(
                                tr!("Packs all images from the image pool onto the gang sheet to save space"),
                            )
                            .clicked()
                    {
                        size_cmd = Some(EngineCommand::AutoDistributePoolImages {
                            only_unassigned: false,
                        });
                    }
                });

                if changed {
                    self.exec(EngineCommand::SetLayoutMode(LayoutMode::FreeComposer(comp)));
                }
                if let Some(cmd) = custom_color_cmd {
                    self.exec(cmd);
                }
                if let Some(cmd) = size_cmd {
                    self.exec(cmd);
                }
            }
        }
    }
}
