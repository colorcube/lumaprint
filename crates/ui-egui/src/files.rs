//! Native file dialogs, image import and drag & drop of files from the desktop.

use crate::*;

pub(crate) fn save_color_image_png(img: &ColorImage, path: &Path) {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let Ok(file) = std::fs::File::create(path) else {
        return;
    };
    let w = img.size[0] as u32;
    let h = img.size[1] as u32;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let Ok(mut writer) = encoder.write_header() else {
        return;
    };
    let mut bytes = Vec::with_capacity(img.pixels.len() * 4);
    for px in &img.pixels {
        bytes.extend_from_slice(&px.to_array());
    }
    let _ = writer.write_image_data(&bytes);
}

/// Downscales `buf` (encoded in `src_space`) and converts it into the monitor color space
/// `display_space`, so thumbnails match the color-managed page preview.
pub(crate) fn default_dialog_start_dir() -> String {
    if let Ok(home) = std::env::var("HOME") {
        let pictures_de = Path::new(&home).join("Bilder");
        if pictures_de.is_dir() {
            return pictures_de.to_string_lossy().into_owned();
        }
        let pictures_en = Path::new(&home).join("Pictures");
        if pictures_en.is_dir() {
            return pictures_en.to_string_lossy().into_owned();
        }
        return home;
    }
    String::from(".")
}

pub(crate) fn is_supported_drop_path(path: &Path) -> bool {
    if path.is_dir() {
        return true;
    }
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "tif" | "tiff" | "png" | "jpg" | "jpeg"
            )
        })
}

pub(crate) fn parse_dropped_or_pasted_path(raw: &str) -> Option<std::path::PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let stripped = if let Some(rest) = trimmed.strip_prefix("file://localhost") {
        rest
    } else if let Some(rest) = trimmed.strip_prefix("file://") {
        rest
    } else {
        trimmed
    };
    let decoded = percent_decode_path(stripped);
    if decoded.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(decoded))
    }
}

pub(crate) fn percent_decode_path(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

impl LumaPrintApp {
    /// Opens a single unified dialog allowing the user to select image files AND/OR folders.
    pub(crate) fn open_native_add_picker(&mut self) {
        if self.dialog_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.dialog_rx = Some(rx);
        let start_dir = default_dialog_start_dir();
        let title = tr!("Add images or folders to the image pool");
        let images_filter = tr!("Images & folders");
        let image_files = tr!("Image files");
        let all_files = tr!("All files");
        let accept = tr!("Add");
        std::thread::spawn(move || {
            let py_script = r#"
import os, sys, ctypes
os.environ.setdefault("QT_QPA_PLATFORMTHEME", "kde")
os.environ["QT_NO_XDG_DESKTOP_PORTAL"] = "1"
os.environ["PLASMA_INTEGRATION_USE_PORTAL"] = "0"

from PyQt6 import sip
from PyQt6.QtCore import QTimer
from PyQt6.QtWidgets import QApplication, QFileDialog, QDialog, QWidget

app = QApplication(sys.argv)
start_dir = sys.argv[1] if len(sys.argv) > 1 else "."
title, images_filter, all_files, accept = sys.argv[2:6]

# Instantiate QFileDialog directly (not subclassed and without DontUseNativeDialog)
# so Qt6's canBeNativeDialog() stays true and loads KDEPlasmaPlatformTheme6's KFileWidget.
dlg = QFileDialog(None, title, start_dir)
dlg.setFileMode(QFileDialog.FileMode.ExistingFiles)
dlg.setNameFilter(
    images_filter + " (*.tif *.tiff *.png *.jpg *.jpeg *.webp *.bmp *.TIF *.TIFF *.PNG *.JPG *.JPEG *.WEBP *.BMP);;" + all_files + " (*)"
)
dlg.setLabelText(QFileDialog.DialogLabel.Accept, accept)

def enable_kde_files_and_dirs():
    try:
        kio_lib = ctypes.CDLL("libKF6KIOFileWidgets.so.6")
        set_mode = kio_lib._ZN11KFileWidget7setModeE6QFlagsIN5KFile4ModeEE
        set_mode.argtypes = [ctypes.c_void_p, ctypes.c_uint]
        set_mode.restype = None
        for top in QApplication.topLevelWidgets():
            for w in top.findChildren(QWidget):
                if w.metaObject().className() == "KFileWidget":
                    ptr = sip.unwrapinstance(w)
                    # KFile::Files (0x4) | KFile::Directory (0x2) | KFile::ExistingOnly (0x8) = 0x0e
                    set_mode(ptr, 0x0e)
                    dlg.setLabelText(QFileDialog.DialogLabel.Accept, accept)
                    return
    except Exception:
        pass

QTimer.singleShot(0, enable_kde_files_and_dirs)
if dlg.exec() == int(QDialog.DialogCode.Accepted):
    sel = dlg.selectedFiles()
    if not sel:
        sel = [dlg.directory().absolutePath()]
    for p in sel:
        print(p)
"#;
            let out = std::process::Command::new("python3")
                .args(["-c", py_script, &start_dir, title, images_filter, all_files, accept])
                .output()
                .and_then(|o| {
                    if o.status.success() || o.status.code() == Some(0) {
                        Ok(o)
                    } else {
                        Err(std::io::Error::other("PyQt6 picker unavailable"))
                    }
                })
                .or_else(|_| {
                    std::process::Command::new("kdialog")
                        .args([
                            "--title",
                            title,
                            "--multiple",
                            "--separate-output",
                            "--getopenfilename",
                            &start_dir,
                            &format!(
                                "{image_files} (*.tif *.tiff *.png *.jpg *.jpeg *.TIF *.TIFF *.PNG *.JPG *.JPEG)|{all_files} (*)"
                            ),
                        ])
                        .output()
                })
                .or_else(|_| {
                    std::process::Command::new("zenity")
                        .args([
                            "--file-selection",
                            "--multiple",
                            "--separator=\n",
                            &format!("--title={title}"),
                            &format!(
                                "--file-filter={image_files} (TIFF, PNG, JPEG) | *.tif *.tiff *.TIF *.TIFF *.png *.PNG *.jpg *.jpeg *.JPG *.JPEG"
                            ),
                            &format!("--file-filter={all_files} | *"),
                        ])
                        .output()
                });
            if let Ok(output) = out {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    let paths: Vec<std::path::PathBuf> = stdout
                        .lines()
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(std::path::PathBuf::from)
                        .collect();
                    if !paths.is_empty() {
                        let _ = tx.send(NativeDialogResult::AddPaths(paths));
                    }
                }
            }
        });
    }

    pub(crate) fn open_native_export_picker(&mut self) {
        if self.dialog_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.dialog_rx = Some(rx);
        let fmt_ext = self.session.doc.export.format.extension();
        let default_path = if self.export_path_input.trim().is_empty() {
            format!("/tmp/lumaprint_sheet.{fmt_ext}")
        } else {
            let mut p = std::path::PathBuf::from(self.export_path_input.trim());
            p.set_extension(fmt_ext);
            p.to_string_lossy().into_owned()
        };
        let filter_str = match self.session.doc.export.format {
            ExportFileFormat::Tiff16 => "16-Bit TIFF (*.tif *.tiff)|16-Bit PNG (*.png)",
            ExportFileFormat::Png16 => "16-Bit PNG (*.png)|16-Bit TIFF (*.tif *.tiff)",
        };
        let title = tr!("Export 16-bit sheet");
        std::thread::spawn(move || {
            let out = std::process::Command::new("kdialog")
                .args([
                    "--title",
                    title,
                    "--getsavefilename",
                    &default_path,
                    filter_str,
                ])
                .output()
                .or_else(|_| {
                    std::process::Command::new("zenity")
                        .args([
                            "--file-selection",
                            "--save",
                            &format!("--filename={default_path}"),
                            &format!("--title={title}"),
                        ])
                        .output()
                });
            if let Ok(output) = out {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    if let Some(target) = stdout.lines().map(str::trim).find(|s| !s.is_empty()) {
                        let _ = tx.send(NativeDialogResult::ExportPrintFile(
                            std::path::PathBuf::from(target),
                        ));
                    }
                }
            }
        });
    }

    pub(crate) fn open_native_icc_picker(&mut self) {
        if self.dialog_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.dialog_rx = Some(rx);
        let start_dir = self
            .session
            .icc_search_dirs
            .iter()
            .find(|d| d.exists())
            .map(|d| d.to_string_lossy().into_owned())
            .unwrap_or_else(default_dialog_start_dir);
        let title = tr!("Select ICC paper profile");
        let icc_profiles = tr!("ICC color profiles");
        let all_files = tr!("All files");
        std::thread::spawn(move || {
            let out = std::process::Command::new("kdialog")
                .args([
                    "--title",
                    title,
                    "--getopenfilename",
                    &start_dir,
                    &format!("{icc_profiles} (*.icc *.icm *.ICC *.ICM)|{all_files} (*)"),
                ])
                .output()
                .or_else(|_| {
                    std::process::Command::new("zenity")
                        .args([
                            "--file-selection",
                            &format!("--title={title}"),
                            &format!(
                                "--file-filter={icc_profiles} (*.icc, *.icm) | *.icc *.icm *.ICC *.ICM"
                            ),
                            &format!("--file-filter={all_files} | *"),
                        ])
                        .output()
                });
            if let Ok(output) = out {
                if output.status.success() {
                    let stdout = String::from_utf8_lossy(&output.stdout);
                    if let Some(target) = stdout.lines().map(str::trim).find(|s| !s.is_empty()) {
                        let _ = tx.send(NativeDialogResult::SelectIccProfile(
                            std::path::PathBuf::from(target),
                        ));
                    }
                }
            }
        });
    }

    pub(crate) fn poll_native_dialog(&mut self, ctx: &Context) {
        let Some(ref rx) = self.dialog_rx else {
            return;
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(80));
        match rx.try_recv() {
            Ok(res) => {
                self.dialog_rx = None;
                match res {
                    NativeDialogResult::AddPaths(paths) => {
                        let mut file_paths = Vec::new();
                        for p in paths {
                            if p.is_dir() {
                                self.import_folder_with_guard(&p);
                            } else {
                                file_paths.push(p.to_string_lossy().into_owned());
                            }
                        }
                        if !file_paths.is_empty() {
                            self.exec(EngineCommand::ImportImageFiles { paths: file_paths });
                        }
                    }
                    NativeDialogResult::ExportPrintFile(mut path) => {
                        if path.extension().is_none() {
                            path.set_extension(self.session.doc.export.format.extension());
                        }
                        let p_str = path.to_string_lossy().into_owned();
                        self.export_path_input = p_str.clone();
                        let exp_dpi = self.session.doc.export.dpi.max(72);
                        match self.session.export_print_file(&path, exp_dpi) {
                            Ok(()) => {
                                let msg = tr!(
                                    "Sheet ({dpi} dpi) exported to '{path}'.",
                                    dpi = exp_dpi,
                                    path = p_str
                                );
                                self.session.status_message = msg.clone();
                                self.print_job_ui_state = PrintJobUiState::Success(msg);
                            }
                            Err(e) => {
                                let err_msg = tr!("Export error: {error}", error = e);
                                self.session.status_message = err_msg.clone();
                                self.print_job_ui_state = PrintJobUiState::Error(err_msg);
                            }
                        }
                    }
                    NativeDialogResult::SelectIccProfile(path) => {
                        let p_str = path.to_string_lossy().into_owned();
                        self.exec(EngineCommand::SetIccProfileSelection {
                            auto_select: false,
                            custom_path: Some(p_str),
                        });
                    }
                }
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.dialog_rx = None;
            }
        }
    }

    pub(crate) fn import_folder_with_guard(&mut self, folder_path: &Path) {
        let paths = scan_folder_for_images(folder_path);
        if paths.is_empty() {
            self.session.status_message = tr!(
                "No supported image files found in '{folder}'.",
                folder = folder_path.display()
            );
        } else if paths.len() > 50 {
            self.pending_folder_import = Some(paths);
        } else {
            self.exec(EngineCommand::ImportImageFiles { paths });
        }
    }

    pub(crate) fn handle_os_dropped_files(&mut self, ctx: &Context) {
        let (dropped, live_pos, has_hovered_files) = ctx.input(|i| {
            (
                i.raw.dropped_files.clone(),
                i.pointer.hover_pos().or_else(|| i.pointer.interact_pos()),
                !i.raw.hovered_files.is_empty(),
            )
        });
        if has_hovered_files {
            ctx.request_repaint();
        }

        if !dropped.is_empty() {
            let mut paths = Vec::new();
            for df in dropped {
                let candidate = if let Some(p) = df.path {
                    parse_dropped_or_pasted_path(&p.to_string_lossy()).or(Some(p))
                } else if !df.name.is_empty() {
                    parse_dropped_or_pasted_path(&df.name)
                } else {
                    None
                };
                if let Some(p) = candidate.filter(|p| is_supported_drop_path(p)) {
                    paths.push(p);
                }
            }
            if !paths.is_empty() {
                if let Some(pos) = live_pos {
                    self.process_os_dropped_paths(paths, Some(pos));
                    return;
                }
                // Under X11 / XWayland XDND, the file manager holds a pointer grab until XdndDrop completes,
                // so `EnterNotify` / `CursorMoved` with `hover_pos()` arrives on the frame right after `dropped_files`.
                self.pending_os_dropped_paths = Some((paths, 3));
                ctx.request_repaint();
                return;
            }
        }

        if let Some((paths, rem)) = self.pending_os_dropped_paths.take() {
            if let Some(pos) = live_pos {
                self.process_os_dropped_paths(paths, Some(pos));
            } else if rem > 1 {
                self.pending_os_dropped_paths = Some((paths, rem - 1));
                ctx.request_repaint();
            } else {
                self.process_os_dropped_paths(paths, self.last_drag_pos);
            }
        }
    }

    pub(crate) fn process_os_dropped_paths(
        &mut self,
        paths: Vec<std::path::PathBuf>,
        drop_pos: Option<Pos2>,
    ) {
        let dropped_in_pool = drop_pos.is_some_and(|p| self.last_pool_rect.contains(p));
        let dropped_in_canvas = drop_pos.is_some_and(|p| self.last_canvas_rect.contains(p));

        let mut collected_files = Vec::new();
        for path in paths {
            if path.is_dir() {
                if dropped_in_pool || !dropped_in_canvas {
                    self.import_folder_with_guard(&path);
                } else {
                    let folder_imgs = scan_folder_for_images(&path);
                    if folder_imgs.len() > 50 {
                        self.pending_folder_import = Some(folder_imgs);
                    } else {
                        collected_files.extend(folder_imgs);
                    }
                }
            } else if is_supported_drop_path(&path) {
                collected_files.push(path.to_string_lossy().into_owned());
            }
        }

        if collected_files.is_empty() {
            return;
        }

        if dropped_in_canvas && !dropped_in_pool {
            let target_slot = drop_pos.and_then(|pos| {
                self.last_slot_screen_rects
                    .iter()
                    .find(|(_, _, r)| r.contains(pos))
                    .map(|&(pi, si, _)| (pi, si))
            });
            self.exec(EngineCommand::ImportAndPlaceOnSheet {
                paths: collected_files,
                target_slot,
            });
        } else {
            self.exec(EngineCommand::ImportImageFiles {
                paths: collected_files,
            });
        }
    }
}
