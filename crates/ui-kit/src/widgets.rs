//! Locale-aware number/length inputs and menu helpers.

use egui::{RichText, Ui};
use lumaprint_geom::DisplayUnit;
use std::ops::RangeInclusive;

/// Locale-aware `DragValue`: displays numbers with the system's decimal separator
/// (e.g. `8.5` for `en_US`, `8,5` for `de_DE`) and accepts both `.` and `,` on input.
pub fn locale_drag<Num: egui::emath::Numeric>(value: &mut Num) -> egui::DragValue<'_> {
    egui::DragValue::new(value)
        .custom_formatter(|n, decimals| {
            lumaprint_i18n::localize_decimal(egui::emath::format_with_decimals_in_range(
                n, decimals,
            ))
        })
        .custom_parser(parse_decimal)
}

/// Locale-aware `Slider`, the counterpart to [`locale_drag`].
pub fn locale_slider<Num: egui::emath::Numeric>(
    value: &mut Num,
    range: RangeInclusive<Num>,
) -> egui::Slider<'_> {
    egui::Slider::new(value, range)
        .custom_formatter(|n, decimals| {
            lumaprint_i18n::localize_decimal(egui::emath::format_with_decimals_in_range(
                n, decimals,
            ))
        })
        .custom_parser(parse_decimal)
}

/// Parses a number typed with decimal comma or point (whitespace and U+2212 minus tolerated).
#[must_use]
pub fn parse_decimal(text: &str) -> Option<f64> {
    let normalized: String = text
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            ',' => '.',
            '−' => '-',
            other => other,
        })
        .collect();
    normalized.parse().ok()
}

#[must_use]
pub fn unit_suffix(unit: DisplayUnit) -> &'static str {
    match unit {
        DisplayUnit::Mm => " mm",
        DisplayUnit::Inch => " in",
    }
}

/// `"210.0 × 297.0 mm"` / `"8.27 × 11.69 in"` with the locale's decimal separator.
#[must_use]
pub fn format_size_in_unit(w_mm: f64, h_mm: f64, unit: DisplayUnit) -> String {
    let raw = match unit {
        DisplayUnit::Mm => format!("{w_mm:.1} × {h_mm:.1} mm"),
        DisplayUnit::Inch => format!("{:.2} × {:.2} in", unit.from_mm(w_mm), unit.from_mm(h_mm)),
    };
    lumaprint_i18n::localize_decimal(raw)
}

/// Millimetres with one decimal using the locale's decimal separator (`112.9` / `112,9`).
#[must_use]
pub fn fmt_mm(mm: f64) -> String {
    lumaprint_i18n::localize_decimal(format!("{mm:.1}"))
}

fn unit_speed_and_decimals(unit: DisplayUnit, speed_mm: f64) -> (f64, usize) {
    match unit {
        DisplayUnit::Mm => (speed_mm, 1),
        DisplayUnit::Inch => ((speed_mm / 25.4).max(0.01), 2),
    }
}

/// Length `DragValue` stored in millimetres, shown and edited in `unit`.
pub fn add_length_drag_enabled(
    ui: &mut Ui,
    enabled: bool,
    val_mm: &mut f64,
    range_mm: RangeInclusive<f64>,
    speed_mm: f64,
    prefix: &str,
    unit: DisplayUnit,
) -> egui::Response {
    let mut display_val = unit.from_mm(*val_mm);
    let min_u = unit.from_mm(*range_mm.start());
    let max_u = unit.from_mm(*range_mm.end());
    let (speed_u, max_dec) = unit_speed_and_decimals(unit, speed_mm);
    let mut dv = locale_drag(&mut display_val)
        .range(min_u..=max_u)
        .speed(speed_u)
        .max_decimals(max_dec)
        .suffix(unit_suffix(unit));
    if !prefix.is_empty() {
        dv = dv.prefix(prefix);
    }
    let resp = ui.add_enabled(enabled, dv);
    if resp.changed() {
        *val_mm = unit
            .to_mm(display_val)
            .clamp(*range_mm.start(), *range_mm.end());
    }
    resp
}

/// [`add_length_drag_enabled`] that is always enabled.
pub fn add_length_drag(
    ui: &mut Ui,
    val_mm: &mut f64,
    range_mm: RangeInclusive<f64>,
    speed_mm: f64,
    prefix: &str,
    unit: DisplayUnit,
) -> egui::Response {
    add_length_drag_enabled(ui, true, val_mm, range_mm, speed_mm, prefix, unit)
}

/// Length `Slider` stored in millimetres, shown and edited in `unit`.
pub fn add_length_slider(
    ui: &mut Ui,
    val_mm: &mut f64,
    range_mm: RangeInclusive<f64>,
    unit: DisplayUnit,
) -> egui::Response {
    let mut display_val = unit.from_mm(*val_mm);
    let min_u = unit.from_mm(*range_mm.start());
    let max_u = unit.from_mm(*range_mm.end());
    let (_, max_dec) = unit_speed_and_decimals(unit, 1.0);
    let resp = ui.add(
        locale_slider(&mut display_val, min_u..=max_u)
            .max_decimals(max_dec)
            .suffix(unit_suffix(unit)),
    );
    if resp.changed() {
        *val_mm = unit
            .to_mm(display_val)
            .clamp(*range_mm.start(), *range_mm.end());
    }
    resp
}

/// Radio menu entry with a right-aligned, dimmed keyboard shortcut.
pub fn menu_radio_with_shortcut(
    ui: &mut Ui,
    checked: bool,
    label: impl Into<egui::WidgetText>,
    shortcut: &str,
) -> egui::Response {
    ui.horizontal(|ui| {
        let resp = ui.radio(checked, label);
        ui.add_space(16.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(shortcut).color(ui.visuals().weak_text_color()));
        });
        resp
    })
    .inner
}

/// Checkbox menu entry with a right-aligned, dimmed keyboard shortcut.
pub fn menu_checkbox_with_shortcut(
    ui: &mut Ui,
    enabled: bool,
    checked: &mut bool,
    label: impl Into<egui::WidgetText>,
    shortcut: &str,
) -> egui::Response {
    ui.add_enabled_ui(enabled, |ui| {
        ui.horizontal(|ui| {
            let resp = ui.checkbox(checked, label);
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(shortcut).color(ui.visuals().weak_text_color()));
            });
            resp
        })
        .inner
    })
    .inner
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_input_accepts_comma_and_point() {
        assert_eq!(parse_decimal("112,9"), Some(112.9));
        assert_eq!(parse_decimal(" 112.9 "), Some(112.9));
        assert_eq!(parse_decimal("−3,5"), Some(-3.5));
        assert_eq!(parse_decimal("12"), Some(12.0));
        assert_eq!(parse_decimal("1,2,3"), None);
        assert_eq!(parse_decimal("abc"), None);
    }

    #[test]
    fn length_drag_and_slider_store_millimetres() {
        let ctx = egui::Context::default();
        let mut mm = 25.4;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                add_length_drag(ui, &mut mm, 0.0..=100.0, 0.5, "", DisplayUnit::Inch);
                add_length_slider(ui, &mut mm, 0.0..=100.0, DisplayUnit::Mm);
                menu_radio_with_shortcut(ui, true, "A", "Ctrl+A");
            });
        });
        assert!((mm - 25.4).abs() < 1e-9);
    }
}

/// Pause between wheel steps (seconds) after which a new wheel gesture starts.
const WHEEL_GESTURE_GAP_S: f64 = 0.5;
/// Typing with pauses shorter than this is one undo step.
const TYPING_GESTURE_GAP_S: f64 = 1.0;

#[derive(Clone, Copy, Default)]
struct GestureState {
    id: u64,
    last_wheel: Option<f64>,
    last_typing: Option<f64>,
}

/// The edit gesture in progress this frame, as a number that changes with every new gesture:
/// a mouse button held (up to and including the frame it is released in), a run of wheel
/// steps less than half a second apart, or a run of typing (text, paste, cut, delete) with
/// pauses under a second. Apps pass this to their engine's undo grouping each frame, so one
/// slider drag, frame drag, run of wheel steps or typed word becomes a single undo step.
pub fn edit_gesture(ctx: &egui::Context) -> Option<u64> {
    let key = egui::Id::new("lumaprint_ui_kit::edit_gesture");
    let (pressed, held, wheel, typing, now) = ctx.input(|i| {
        let typing = i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Text(_)
                    | egui::Event::Paste(_)
                    | egui::Event::Cut
                    | egui::Event::Key {
                        key: egui::Key::Backspace | egui::Key::Delete | egui::Key::Enter,
                        pressed: true,
                        ..
                    }
            )
        });
        (
            i.pointer.any_pressed(),
            i.pointer.any_down() || i.pointer.any_released(),
            i.raw_scroll_delta != egui::Vec2::ZERO,
            typing,
            i.time,
        )
    });
    let mut st: GestureState = ctx.data(|d| d.get_temp(key)).unwrap_or_default();
    let wheel_running = st.last_wheel.is_some_and(|t| now - t < WHEEL_GESTURE_GAP_S);
    let typing_running = st
        .last_typing
        .is_some_and(|t| now - t < TYPING_GESTURE_GAP_S);
    if pressed || (wheel && !wheel_running) || (typing && !typing_running) {
        st.id = st.id.wrapping_add(1);
    }
    if pressed {
        st.last_wheel = None;
        st.last_typing = None;
    }
    if wheel {
        st.last_wheel = Some(now);
    }
    if typing {
        st.last_typing = Some(now);
    }
    let active = held
        || st.last_wheel.is_some_and(|t| now - t < WHEEL_GESTURE_GAP_S)
        || st
            .last_typing
            .is_some_and(|t| now - t < TYPING_GESTURE_GAP_S);
    ctx.data_mut(|d| d.insert_temp(key, st));
    active.then_some(st.id)
}
