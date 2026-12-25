//! Panic-safe C ABI between the LumaPrint shell model ([`lumaprint_shell::controller`]) and the
//! native KDE Frameworks 6 / Qt 6 shell `lumaprint-kde`.
//!
//! Commands, actions and view models cross the boundary as UTF-8 JSON strings, pixels as
//! owned buffers ([`LpImage`]). Every entry point catches panics and treats null pointers as
//! "nothing to do". Strings and images returned to C must be released with
//! [`lp_string_free`] / [`lp_image_free`].
#![cfg_attr(
    not(test),
    deny(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::unimplemented,
        clippy::todo,
        clippy::unreachable
    )
)]

pub mod wayland_probe;

use lumaprint_engine::EngineCommand;
use lumaprint_shell::controller::{Controller, DragStart, Modifiers, ShellAction};
use lumaprint_shell::images::{self, Rgba};
use serde_json::{Value, json};
use std::ffi::{CStr, CString, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Opaque handle owning the controller and its engine session.
pub struct LpShell {
    ctrl: Controller,
}

/// An owned pixel buffer: `width × height` pixels with 4 channels (`RGBA`) of
/// `bytes_per_channel` bytes (1 = 8 bit, 2 = 16 bit native endian). `data` is null when empty.
#[repr(C)]
pub struct LpImage {
    pub width: u32,
    pub height: u32,
    pub bytes_per_channel: u32,
    pub data: *mut u8,
    pub len: usize,
}

impl LpImage {
    const fn empty() -> Self {
        Self {
            width: 0,
            height: 0,
            bytes_per_channel: 0,
            data: std::ptr::null_mut(),
            len: 0,
        }
    }

    /// Takes the pixels as 64-bit words: every scanline of an RGBA image (4 or 8 bytes per
    /// pixel) then starts 8-byte aligned, which QImage needs to use the buffer without a copy.
    /// `len` counts the bytes of pixel data; the last word may carry padding.
    fn from_words(
        width: u32,
        height: u32,
        bytes_per_channel: u32,
        len: usize,
        words: Vec<u64>,
    ) -> Self {
        let boxed = words.into_boxed_slice();
        debug_assert_eq!(boxed.len(), len.div_ceil(8));
        Self {
            width,
            height,
            bytes_per_channel,
            data: Box::into_raw(boxed).cast::<u8>(),
            len,
        }
    }

    fn from_rgba8(img: Rgba<u8>) -> Self {
        let len = img.data.len();
        let words = img
            .data
            .chunks(8)
            .map(|c| {
                let mut b = [0u8; 8];
                for (dst, src) in b.iter_mut().zip(c) {
                    *dst = *src;
                }
                u64::from_ne_bytes(b)
            })
            .collect();
        Self::from_words(img.width, img.height, 1, len, words)
    }

    fn from_rgba16(img: Rgba<u16>) -> Self {
        let len = img.data.len() * 2;
        let words = img
            .data
            .chunks(4)
            .map(|c| {
                let mut b = [0u8; 8];
                for (dst, v) in b.as_chunks_mut::<2>().0.iter_mut().zip(c) {
                    *dst = v.to_ne_bytes();
                }
                u64::from_ne_bytes(b)
            })
            .collect();
        Self::from_words(img.width, img.height, 2, len, words)
    }
}

fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

/// Borrowed C string as `&str` (`None` for null or invalid UTF-8).
fn c_str<'a>(ptr: *const c_char) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: the caller passes a valid NUL-terminated string that outlives this call.
    unsafe { CStr::from_ptr(ptr) }.to_str().ok()
}

fn to_c_string(text: String) -> *mut c_char {
    let clean: String = text.chars().filter(|c| *c != '\0').collect();
    CString::new(clean).map_or(std::ptr::null_mut(), CString::into_raw)
}

fn shell<'a>(handle: *mut LpShell) -> Option<&'a mut LpShell> {
    if handle.is_null() {
        None
    } else {
        // SAFETY: the handle comes from `lp_create` and is used from one thread only.
        Some(unsafe { &mut *handle })
    }
}

/// Creates the shell model. With `persist_settings` the settings of the last run are restored
/// from the settings file shared with the egui shell, and [`lp_save_settings`] writes them.
#[unsafe(no_mangle)]
pub extern "C" fn lp_create(persist_settings: bool) -> *mut LpShell {
    guard(std::ptr::null_mut(), || {
        lumaprint_i18n::set_language(lumaprint_i18n::Language::from_env());
        let mut ctrl = Controller::default();
        if persist_settings {
            ctrl.enable_settings_persistence();
        }
        Box::into_raw(Box::new(LpShell { ctrl }))
    })
}

/// Destroys a handle from [`lp_create`] (null is ignored).
#[unsafe(no_mangle)]
pub extern "C" fn lp_destroy(handle: *mut LpShell) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: the handle comes from `lp_create` and is not used afterwards.
        drop(unsafe { Box::from_raw(handle) });
    }));
}

/// Frees a string returned by this library (null is ignored).
#[unsafe(no_mangle)]
pub extern "C" fn lp_string_free(text: *mut c_char) {
    if text.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `text` was created by `CString::into_raw` in this library.
        drop(unsafe { CString::from_raw(text) });
    }));
}

/// Frees the pixels of an image filled by this library and resets it.
#[unsafe(no_mangle)]
pub extern "C" fn lp_image_free(image: *mut LpImage) {
    if image.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        // SAFETY: `image` points to an `LpImage` filled by this library.
        let img = unsafe { &mut *image };
        if !img.data.is_null() {
            // SAFETY: `data` comes from `Box::into_raw` of a boxed `[u64]` of `len.div_ceil(8)`
            // words (`LpImage::from_words`).
            drop(unsafe {
                Box::from_raw(std::ptr::slice_from_raw_parts_mut(
                    img.data.cast::<u64>(),
                    img.len.div_ceil(8),
                ))
            });
        }
        *img = LpImage::empty();
    }));
}

/// Counter that increases with every change of the model.
#[unsafe(no_mangle)]
pub extern "C" fn lp_generation(handle: *mut LpShell) -> u64 {
    guard(0, || shell(handle).map_or(0, |s| s.ctrl.generation()))
}

/// Runs an engine command given as JSON (`"Undo"`, `{"SetCopies":3}`, …). Errors become
/// notices. Returns `false` when the JSON is invalid or the command failed.
#[unsafe(no_mangle)]
pub extern "C" fn lp_exec(handle: *mut LpShell, command_json: *const c_char) -> bool {
    guard(false, || {
        let (Some(s), Some(text)) = (shell(handle), c_str(command_json)) else {
            return false;
        };
        match serde_json::from_str::<EngineCommand>(text) {
            Ok(cmd) => s.ctrl.exec(cmd),
            Err(e) => {
                s.ctrl.error(format!("invalid command {text}: {e}"));
                false
            }
        }
    })
}

/// Runs a shell action given as JSON (see `lumaprint_shell::controller::ShellAction`).
#[unsafe(no_mangle)]
pub extern "C" fn lp_action(handle: *mut LpShell, action_json: *const c_char) -> bool {
    guard(false, || {
        let (Some(s), Some(text)) = (shell(handle), c_str(action_json)) else {
            return false;
        };
        match serde_json::from_str::<ShellAction>(text) {
            Ok(action) => {
                s.ctrl.action(action);
                true
            }
            Err(e) => {
                s.ctrl.error(format!("invalid action {text}: {e}"));
                false
            }
        }
    })
}

/// Answers a named query with JSON (`args_json` may be null). See `lumaprint_shell::vm`.
/// Besides the view models: `print`, `export {path}`, `refresh_status`, `notices`,
/// `scan_folder {path}`, `user_guide`, `studio_paper`.
#[unsafe(no_mangle)]
pub extern "C" fn lp_query(
    handle: *mut LpShell,
    name: *const c_char,
    args_json: *const c_char,
) -> *mut c_char {
    guard(std::ptr::null_mut(), || {
        let (Some(s), Some(name)) = (shell(handle), c_str(name)) else {
            return std::ptr::null_mut();
        };
        let args: Value = c_str(args_json)
            .and_then(|t| serde_json::from_str(t).ok())
            .unwrap_or(Value::Null);
        let out = query(&mut s.ctrl, name, &args);
        to_c_string(out.to_string())
    })
}

fn query(ctrl: &mut Controller, name: &str, args: &Value) -> Value {
    let arg_str = |key: &str| args.get(key).and_then(Value::as_str).unwrap_or_default();
    match name {
        "refresh_status" => {
            ctrl.refresh_printer_status();
            Value::Bool(true)
        }
        // Jobs on their own threads: start answers {"ok": true, "id": n} or the feedback of
        // a refused start; "job.poll" answers a JobStatus (null once forgotten).
        "job.print" => job_started(ctrl.start_print()),
        "job.export" => job_started(ctrl.start_export(arg_str("path"))),
        "job.import" => {
            let paths: Vec<String> = args
                .get("paths")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default();
            let place = args.get("place").and_then(|p| {
                let start_page = usize::try_from(p.get("start_page")?.as_u64()?).ok()?;
                let target_slot = p.get("target_slot").and_then(|t| {
                    let pair = t.as_array()?;
                    Some((
                        usize::try_from(pair.first()?.as_u64()?).ok()?,
                        usize::try_from(pair.get(1)?.as_u64()?).ok()?,
                    ))
                });
                Some(lumaprint_engine::ImportPlacement {
                    start_page,
                    target_slot,
                })
            });
            json!({ "ok": true, "id": ctrl.start_import(paths, place) })
        }
        "job.poll" => {
            let id = args.get("id").and_then(Value::as_u64).unwrap_or_default();
            ctrl.poll_job(id)
                .and_then(|s| serde_json::to_value(s).ok())
                .unwrap_or(Value::Null)
        }
        "job.cancel" => {
            if let Some(id) = args.get("id").and_then(Value::as_u64) {
                ctrl.cancel_job(id);
            }
            Value::Bool(true)
        }
        "jobs" => json!({
            "ids": ctrl.job_ids(),
            "output_running": ctrl.output_job_running(),
        }),
        "notices" => serde_json::to_value(ctrl.take_notices()).unwrap_or(Value::Null),
        "save_settings" => {
            ctrl.save_settings_if_changed();
            Value::Bool(true)
        }
        "scan_folder" => Value::from(lumaprint_engine::scan_folder_for_images(arg_str("path"))),
        "user_guide" => Value::from(lumaprint_shell::guide::resolve_user_guide_target(
            lumaprint_i18n::language(),
        )),
        "studio_paper" => {
            let (paper, printable) = ctrl.studio_paper();
            json!({ "paper": paper, "printable": printable })
        }
        "set_screen_pixels_per_mm" => {
            let v = args.get("value").and_then(Value::as_f64).map(|v| v as f32);
            ctrl.set_screen_pixels_per_mm(v);
            ctrl.touch();
            Value::Bool(true)
        }
        "wayland_probe" => wayland_json(),
        // Developer aid (LUMAPRINT_KDE_DEMO=3): the scene of the overview screenshot.
        "demo_overview" => {
            let ok = ctrl.session.setup_overview_screenshot_scene().is_ok();
            ctrl.touch();
            Value::from(ok)
        }
        _ => lumaprint_shell::vm::query(ctrl, name, args),
    }
}

fn job_started(started: Result<u64, lumaprint_shell::controller::JobFeedback>) -> Value {
    match started {
        Ok(id) => json!({ "ok": true, "id": id }),
        Err(feedback) => json!({ "ok": false, "message": feedback.message }),
    }
}

/// Handles a pointer event of the canvas (JSON) and returns the answer as JSON.
///
/// Event: `{"type": "hover"|"click"|"double_click"|"drag_start"|"drag_move"|"drag_end"|
/// "wheel"|"context"|"handles", "page": n, "x": mm, "y": mm, "mm_per_px": f,
/// "shift"/"alt"/"ctrl": bool, "delta": f, "slot": n}`.
#[unsafe(no_mangle)]
pub extern "C" fn lp_canvas_event(handle: *mut LpShell, event_json: *const c_char) -> *mut c_char {
    guard(std::ptr::null_mut(), || {
        let (Some(s), Some(text)) = (shell(handle), c_str(event_json)) else {
            return std::ptr::null_mut();
        };
        let Ok(ev) = serde_json::from_str::<Value>(text) else {
            return std::ptr::null_mut();
        };
        to_c_string(canvas_event(&mut s.ctrl, &ev).to_string())
    })
}

fn canvas_event(ctrl: &mut Controller, ev: &Value) -> Value {
    let f = |k: &str| ev.get(k).and_then(Value::as_f64).unwrap_or(0.0);
    let b = |k: &str| ev.get(k).and_then(Value::as_bool).unwrap_or(false);
    let page = ev
        .get("page")
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
        .unwrap_or(ctrl.session.doc.active_page_index);
    let pos = (f("x"), f("y"));
    let mm_per_px = f("mm_per_px").max(1e-4);
    let mods = Modifiers {
        shift: b("shift"),
        alt: b("alt"),
        ctrl: b("ctrl"),
    };
    match ev.get("type").and_then(Value::as_str).unwrap_or_default() {
        "hover" => json!({ "cursor": ctrl.hover_cursor(page, pos, mods, mm_per_px) }),
        "click" => {
            ctrl.click(page, pos, mm_per_px);
            json!({})
        }
        "double_click" => json!({ "open_crop": ctrl.double_click(page, pos, mm_per_px) }),
        "drag_start" => match ctrl.drag_start(page, pos, mods, mm_per_px) {
            DragStart::None => json!({ "mode": "none" }),
            DragStart::Internal { cursor } => json!({ "mode": "internal", "cursor": cursor }),
            DragStart::DragAndDrop(payload) => json!({ "mode": "dnd", "payload": payload }),
        },
        "drag_move" => {
            ctrl.drag_move(pos);
            json!({})
        }
        "drag_end" => {
            ctrl.drag_end();
            json!({})
        }
        "wheel" => json!({ "handled": ctrl.wheel(page, pos, f("delta"), mods) }),
        "context" => {
            serde_json::to_value(ctrl.slot_context(page, pos, mm_per_px)).unwrap_or(Value::Null)
        }
        "handles" => {
            let slot = ev
                .get("slot")
                .and_then(Value::as_u64)
                .and_then(|v| usize::try_from(v).ok())
                .unwrap_or(0);
            json!({ "visible": ctrl.handles_visible(page, slot, mods.shift) })
        }
        "drop_slot" => json!({ "slot": ctrl.drop_slot_at(page, pos) }),
        _ => Value::Null,
    }
}

/// Renders sheet `page` at `dpi` for the canvas surface: 16-bit RGBA in the display colour
/// space. Returns `false` (and an empty image) on failure.
#[unsafe(no_mangle)]
pub extern "C" fn lp_render_sheet(
    handle: *mut LpShell,
    page: u32,
    dpi: u32,
    out: *mut LpImage,
) -> bool {
    fill_image(out, || {
        let s = shell(handle)?;
        let page = usize::try_from(page).ok()?;
        images::sheet_preview(&s.ctrl, page, dpi).map(LpImage::from_rgba16)
    })
}

/// Renders a sheet thumbnail (8-bit sRGB RGBA, long edge about `long_px`).
#[unsafe(no_mangle)]
pub extern "C" fn lp_sheet_thumbnail(
    handle: *mut LpShell,
    page: u32,
    long_px: u32,
    out: *mut LpImage,
) -> bool {
    fill_image(out, || {
        let s = shell(handle)?;
        let page = usize::try_from(page).ok()?;
        images::sheet_thumbnail(&s.ctrl, page, long_px).map(LpImage::from_rgba8)
    })
}

/// A pool image thumbnail that fits `max_w × max_h` (8-bit sRGB RGBA).
#[unsafe(no_mangle)]
pub extern "C" fn lp_image_thumbnail(
    handle: *mut LpShell,
    image_id: u64,
    max_w: u32,
    max_h: u32,
    out: *mut LpImage,
) -> bool {
    fill_image(out, || {
        let s = shell(handle)?;
        images::image_thumbnail(&s.ctrl, image_id, max_w, max_h).map(LpImage::from_rgba8)
    })
}

fn fill_image(out: *mut LpImage, make: impl FnOnce() -> Option<LpImage>) -> bool {
    if out.is_null() {
        return false;
    }
    let img = guard(None, make);
    let ok = img.is_some();
    // SAFETY: `out` points to a caller-owned `LpImage` whose old pixels were freed.
    unsafe { *out = img.unwrap_or(LpImage::empty()) };
    ok
}

/// Translates an English UI text into the language of the system locale.
#[unsafe(no_mangle)]
pub extern "C" fn lp_tr(english: *const c_char) -> *mut c_char {
    guard(std::ptr::null_mut(), || {
        let Some(text) = c_str(english) else {
            return std::ptr::null_mut();
        };
        to_c_string(lumaprint_i18n::tr_dyn(text))
    })
}

/// Two-letter code of the UI language (`"de"`, `"en"`).
#[unsafe(no_mangle)]
pub extern "C" fn lp_language() -> *mut c_char {
    guard(std::ptr::null_mut(), || {
        to_c_string(lumaprint_i18n::language().code().to_string())
    })
}

/// The app version (`CARGO_PKG_VERSION`).
#[unsafe(no_mangle)]
pub extern "C" fn lp_version() -> *mut c_char {
    guard(std::ptr::null_mut(), || {
        to_c_string(env!("CARGO_PKG_VERSION").to_string())
    })
}

fn wayland_json() -> Value {
    let d = wayland_probe::probe_wayland_color_management();
    // LumaPrint has no BT.2020 working space: such monitors get Display P3.
    let space = |s: wayland_probe::DisplayColorSpace| match s {
        wayland_probe::DisplayColorSpace::Srgb => "Srgb",
        wayland_probe::DisplayColorSpace::AdobeRgb1998 => "AdobeRgb1998",
        wayland_probe::DisplayColorSpace::DisplayP3
        | wayland_probe::DisplayColorSpace::Rec2020Srgb => "DisplayP3",
    };
    json!({
        "is_wayland": d.is_wayland,
        "protocol_supported": d.protocol_supported,
        "parametric_supported": d.parametric_supported,
        "supports_display_p3": d.supports_display_p3,
        "supports_adobe_rgb": d.supports_adobe_rgb,
        "output_count": d.output_count,
        "any_wide_gamut_output": d.any_wide_gamut_output,
        "detected_gamut": d.detected_gamut.name(),
        "recommended_space": space(d.recommended_space),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_are_aligned_and_keep_their_pixels() {
        let px16: Vec<u16> = (0..3 * 2 * 4).map(|v| v * 1000 + 1).collect();
        let mut img = LpImage::from_rgba16(Rgba {
            width: 3,
            height: 2,
            data: px16.clone(),
        });
        assert_eq!(img.data as usize % 8, 0);
        assert_eq!(img.len, px16.len() * 2);
        let bytes = unsafe { std::slice::from_raw_parts(img.data, img.len) };
        let back: Vec<u16> = bytes
            .chunks(2)
            .map(|c| u16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(back, px16);
        lp_image_free(&mut img);
        assert!(img.data.is_null());

        // 3 × 1 pixels of 8 bit = 12 bytes: the last word is padded.
        let px8: Vec<u8> = (1..=12).collect();
        let mut img = LpImage::from_rgba8(Rgba {
            width: 3,
            height: 1,
            data: px8.clone(),
        });
        assert_eq!(img.data as usize % 8, 0);
        assert_eq!(img.len, 12);
        assert_eq!(
            unsafe { std::slice::from_raw_parts(img.data, img.len) },
            &px8[..]
        );
        lp_image_free(&mut img);
    }

    fn q(h: *mut LpShell, name: &str, args: &str) -> Value {
        let n = CString::new(name).unwrap();
        let a = CString::new(args).unwrap();
        let out = lp_query(h, n.as_ptr(), a.as_ptr());
        assert!(!out.is_null());
        let text = unsafe { CStr::from_ptr(out) }.to_str().unwrap().to_owned();
        lp_string_free(out);
        serde_json::from_str(&text).unwrap()
    }

    #[test]
    fn command_query_and_render_round_trip() {
        let h = lp_create(false);
        assert!(!h.is_null());
        let cmd = CString::new("\"AddDemoImages\"").unwrap();
        assert!(lp_exec(h, cmd.as_ptr()));
        let pool = q(h, "pool", "null");
        assert_eq!(pool.as_array().map(Vec::len), Some(2));
        let state = q(h, "state", "null");
        assert_eq!(state["can_undo"], Value::Bool(true));

        let mut img = LpImage::empty();
        assert!(lp_render_sheet(h, 0, 20, &mut img));
        assert_eq!(img.bytes_per_channel, 2);
        assert_eq!(img.len, img.width as usize * img.height as usize * 8);
        lp_image_free(&mut img);
        assert!(img.data.is_null());

        assert!(lp_image_thumbnail(h, 1, 50, 50, &mut img));
        assert_eq!(img.bytes_per_channel, 1);
        lp_image_free(&mut img);
        lp_destroy(h);
    }

    #[test]
    fn jobs_start_poll_and_finish_through_queries() {
        let h = lp_create(false);
        let cmd = CString::new("\"AddDemoImages\"").unwrap();
        assert!(lp_exec(h, cmd.as_ptr()));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("out.png");
        let started = q(
            h,
            "job.export",
            &json!({ "path": path.display().to_string() }).to_string(),
        );
        assert_eq!(started["ok"], Value::Bool(true));
        let id = started["id"].as_u64().unwrap();
        assert_eq!(q(h, "jobs", "null")["output_running"], Value::Bool(true));
        let refused = q(h, "job.print", "null");
        assert_eq!(refused["ok"], Value::Bool(false));
        let start = std::time::Instant::now();
        let status = loop {
            let s = q(h, "job.poll", &json!({ "id": id }).to_string());
            if s["running"] == Value::Bool(false) {
                break s;
            }
            assert!(start.elapsed().as_secs() < 60);
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!(status["feedback"]["ok"], Value::Bool(true), "{status}");
        assert!(path.exists());
        assert_eq!(
            q(h, "job.poll", &json!({ "id": id }).to_string()),
            Value::Null
        );
        lp_destroy(h);
    }

    #[test]
    fn bad_input_is_rejected_without_panic() {
        let h = lp_create(false);
        let bad = CString::new("{not json").unwrap();
        assert!(!lp_exec(h, bad.as_ptr()));
        assert!(!lp_action(h, bad.as_ptr()));
        assert!(!lp_exec(std::ptr::null_mut(), bad.as_ptr()));
        assert!(!lp_exec(h, std::ptr::null()));
        let notices = q(h, "notices", "null");
        assert_eq!(notices.as_array().map(Vec::len), Some(2));
        let mut img = LpImage::empty();
        assert!(!lp_image_thumbnail(h, 999, 10, 10, &mut img));
        lp_destroy(h);
        lp_destroy(std::ptr::null_mut());
    }

    #[test]
    fn canvas_click_selects_a_slot() {
        let h = lp_create(false);
        let cmd = CString::new("\"AddDemoImages\"").unwrap();
        lp_exec(h, cmd.as_ptr());
        let place = CString::new(
            r#"{"PlacePoolImageOnSheet":{"image_id":2,"page_index":0,"slot_index":0}}"#,
        )
        .unwrap();
        assert!(lp_exec(h, place.as_ptr()));
        let solved = q(h, "solved", r#"{"page":0}"#);
        let r = &solved["slots"][0]["image_draw_rect_mm"];
        let x = r["x_mm"].as_f64().unwrap() + 5.0;
        let y = r["y_mm"].as_f64().unwrap() + 5.0;
        let ev = CString::new(format!(
            r#"{{"type":"click","page":0,"x":{x},"y":{y},"mm_per_px":0.3}}"#
        ))
        .unwrap();
        let out = lp_canvas_event(h, ev.as_ptr());
        lp_string_free(out);
        assert_eq!(q(h, "state", "null")["slot_selected"], Value::Bool(true));
        let tr = CString::new("Undo").unwrap();
        let t = lp_tr(tr.as_ptr());
        assert!(!t.is_null());
        lp_string_free(t);
        lp_destroy(h);
    }
}
