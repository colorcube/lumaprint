//! Safe Rust Wayland `wp_color_manager_v1` capability probe (from LumaView).
//!
//! Queries the active Wayland compositor (e.g. KWin 6) for color-management protocol support,
//! supported parametric primaries / transfer functions, and output gamut descriptions so the
//! Qt6 `QOpenGLWindow` subsurface can declare the optimal handoff `QColorSpace` automatically
//! without requiring any user configuration.

/// Colour space for the canvas surface handoff to the compositor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum DisplayColorSpace {
    #[default]
    Srgb = 0,
    DisplayP3 = 1,
    AdobeRgb1998 = 2,
    /// BT.2020 primaries with the sRGB curve (LumaPrint maps it to Display P3).
    Rec2020Srgb = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum DetectedMonitorGamut {
    #[default]
    Unknown = 0,
    Srgb = 1,
    DisplayP3 = 2,
    AdobeRgb = 3,
    Bt2020 = 4,
}

impl DetectedMonitorGamut {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unknown => "Unknown",
            Self::Srgb => "sRGB",
            Self::DisplayP3 => "Display P3",
            Self::AdobeRgb => "Adobe RGB (1998)",
            Self::Bt2020 => "BT.2020",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaylandColorDiagnostics {
    pub is_wayland: bool,
    pub protocol_supported: bool,
    pub parametric_supported: bool,
    pub icc_v2_v4_supported: bool,
    pub supports_display_p3: bool,
    pub supports_adobe_rgb: bool,
    pub supports_bt2020: bool,
    pub output_count: u32,
    pub any_wide_gamut_output: bool,
    pub has_icc_output_profile: bool,
    pub detected_gamut: DetectedMonitorGamut,
    /// Recommended handoff color space for 10/16-bit OpenGL surfaces.
    pub recommended_space: DisplayColorSpace,
    /// Recommended handoff color space if the EGL window config only exposes 8-bit channels.
    pub recommended_space_8bit: DisplayColorSpace,
}

impl Default for WaylandColorDiagnostics {
    fn default() -> Self {
        Self {
            is_wayland: false,
            protocol_supported: false,
            parametric_supported: false,
            icc_v2_v4_supported: false,
            supports_display_p3: false,
            supports_adobe_rgb: false,
            supports_bt2020: false,
            output_count: 0,
            any_wide_gamut_output: false,
            has_icc_output_profile: false,
            detected_gamut: DetectedMonitorGamut::Unknown,
            recommended_space: DisplayColorSpace::Srgb,
            recommended_space_8bit: DisplayColorSpace::Srgb,
        }
    }
}

#[cfg(target_os = "linux")]
mod linux_impl {
    use super::{DetectedMonitorGamut, DisplayColorSpace, WaylandColorDiagnostics};
    use wayland_client::globals::{GlobalListContents, registry_queue_init};
    use wayland_client::protocol::wl_output::{self, WlOutput};
    use wayland_client::protocol::wl_registry;
    use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
    use wayland_protocols::wp::color_management::v1::client::{
        wp_color_management_output_v1::{self, WpColorManagementOutputV1},
        wp_color_manager_v1::{self, Feature, Primaries, TransferFunction, WpColorManagerV1},
        wp_image_description_info_v1::{self, WpImageDescriptionInfoV1},
        wp_image_description_v1::{self, WpImageDescriptionV1},
    };

    #[derive(Default)]
    struct ProbeState {
        diag: WaylandColorDiagnostics,
        manager_done: bool,
        pending_info: usize,
        supports_srgb_tf: bool,
        supports_gamma22_tf: bool,
        seen_p3: bool,
        seen_adobe: bool,
        seen_bt2020: bool,
        seen_srgb: bool,
        failed_descs: usize,
    }

    impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for ProbeState {
        fn event(
            _state: &mut Self,
            _proxy: &wl_registry::WlRegistry,
            _event: wl_registry::Event,
            _data: &GlobalListContents,
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<WlOutput, ()> for ProbeState {
        fn event(
            _state: &mut Self,
            _proxy: &WlOutput,
            _event: wl_output::Event,
            _data: &(),
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<WpColorManagerV1, ()> for ProbeState {
        fn event(
            state: &mut Self,
            _proxy: &WpColorManagerV1,
            event: wp_color_manager_v1::Event,
            _data: &(),
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
        ) {
            match event {
                wp_color_manager_v1::Event::SupportedFeature {
                    feature: WEnum::Value(f),
                } => match f {
                    Feature::Parametric => state.diag.parametric_supported = true,
                    Feature::IccV2V4 => state.diag.icc_v2_v4_supported = true,
                    _ => {}
                },
                wp_color_manager_v1::Event::SupportedPrimariesNamed {
                    primaries: WEnum::Value(p),
                } => match p {
                    Primaries::DisplayP3 => state.diag.supports_display_p3 = true,
                    Primaries::AdobeRgb => state.diag.supports_adobe_rgb = true,
                    Primaries::Bt2020 => state.diag.supports_bt2020 = true,
                    _ => {}
                },
                wp_color_manager_v1::Event::SupportedTfNamed {
                    tf: WEnum::Value(t),
                } => match t {
                    TransferFunction::Srgb | TransferFunction::CompoundPower24 => {
                        state.supports_srgb_tf = true;
                    }
                    TransferFunction::Gamma22 => {
                        state.supports_gamma22_tf = true;
                    }
                    _ => {}
                },
                wp_color_manager_v1::Event::Done => {
                    state.manager_done = true;
                }
                _ => {}
            }
        }
    }

    impl Dispatch<WpColorManagementOutputV1, ()> for ProbeState {
        fn event(
            _state: &mut Self,
            _proxy: &WpColorManagementOutputV1,
            _event: wp_color_management_output_v1::Event,
            _data: &(),
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
        ) {
        }
    }

    impl Dispatch<WpImageDescriptionV1, ()> for ProbeState {
        fn event(
            state: &mut Self,
            proxy: &WpImageDescriptionV1,
            event: wp_image_description_v1::Event,
            _data: &(),
            _conn: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            match event {
                wp_image_description_v1::Event::Ready { .. } => {
                    let _info = proxy.get_information(qh, ());
                }
                wp_image_description_v1::Event::Failed { .. } => {
                    state.failed_descs += 1;
                    state.pending_info = state.pending_info.saturating_sub(1);
                }
                _ => {}
            }
        }
    }

    impl Dispatch<WpImageDescriptionInfoV1, ()> for ProbeState {
        fn event(
            state: &mut Self,
            _proxy: &WpImageDescriptionInfoV1,
            event: wp_image_description_info_v1::Event,
            _data: &(),
            _conn: &Connection,
            _qh: &QueueHandle<Self>,
        ) {
            match event {
                wp_image_description_info_v1::Event::IccFile { .. } => {
                    state.diag.has_icc_output_profile = true;
                }
                wp_image_description_info_v1::Event::PrimariesNamed {
                    primaries: WEnum::Value(p),
                } => match p {
                    Primaries::Bt2020 => state.seen_bt2020 = true,
                    Primaries::AdobeRgb => state.seen_adobe = true,
                    Primaries::DisplayP3 | Primaries::DciP3 => state.seen_p3 = true,
                    Primaries::Srgb => state.seen_srgb = true,
                    _ => {}
                },
                wp_image_description_info_v1::Event::Primaries { r_x, g_x, g_y, .. } => {
                    // Wayland sends chromaticity coordinates scaled by 1_000_000.
                    // Classify rough gamut coverage against sRGB (r_x ~ 640k, g_x ~ 300k, g_y ~ 600k).
                    if r_x >= 695_000 && g_y >= 760_000 {
                        state.seen_bt2020 = true;
                    } else if g_x <= 235_000 && g_y >= 685_000 {
                        state.seen_adobe = true;
                    } else if r_x >= 665_000 && g_y >= 660_000 {
                        state.seen_p3 = true;
                    } else {
                        state.seen_srgb = true;
                    }
                }
                wp_image_description_info_v1::Event::Done => {
                    state.pending_info = state.pending_info.saturating_sub(1);
                }
                _ => {}
            }
        }
    }

    pub fn probe() -> WaylandColorDiagnostics {
        if std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return WaylandColorDiagnostics::default();
        }
        let Ok(conn) = Connection::connect_to_env() else {
            return WaylandColorDiagnostics::default();
        };
        let Ok((globals, mut queue)) = registry_queue_init::<ProbeState>(&conn) else {
            return WaylandColorDiagnostics {
                is_wayland: true,
                ..Default::default()
            };
        };

        let mut state = ProbeState::default();
        state.diag.is_wayland = true;
        let qh = queue.handle();

        let cm_manager: Option<WpColorManagerV1> = globals.bind(&qh, 1..=2, ()).ok();
        let Some(manager) = cm_manager else {
            return state.diag;
        };
        state.diag.protocol_supported = true;

        // Collect outputs and query their image descriptions.
        let mut outputs: Vec<WlOutput> = Vec::new();
        globals.contents().with_list(|list| {
            for global in list {
                if global.interface == "wl_output" {
                    let out = globals.registry().bind::<WlOutput, _, _>(
                        global.name,
                        global.version.min(4),
                        &qh,
                        (),
                    );
                    outputs.push(out);
                }
            }
        });
        state.diag.output_count = outputs.len() as u32;

        // First roundtrip receives supported features/primaries/tfs.
        if queue.roundtrip(&mut state).is_err() {
            return state.diag;
        }

        let mut cm_outputs: Vec<WpColorManagementOutputV1> = Vec::new();
        let mut descs: Vec<WpImageDescriptionV1> = Vec::new();
        for out in &outputs {
            let cm_out = manager.get_output(out, &qh, ());
            let desc = cm_out.get_image_description(&qh, ());
            cm_outputs.push(cm_out);
            descs.push(desc);
            state.pending_info += 1;
        }

        // Roundtrip up to 3 times to receive ready + information + done events.
        for _ in 0..3 {
            if state.pending_info == 0 && state.manager_done {
                break;
            }
            if queue.roundtrip(&mut state).is_err() {
                break;
            }
        }

        for desc in descs {
            desc.destroy();
        }
        for cm_out in cm_outputs {
            cm_out.destroy();
        }
        for out in outputs {
            out.release();
        }
        manager.destroy();
        let _ = conn.flush();

        let wide_seen = state.seen_bt2020 || state.seen_adobe || state.seen_p3;
        state.diag.any_wide_gamut_output = wide_seen;
        state.diag.detected_gamut = if state.seen_bt2020 || (state.seen_adobe && state.seen_p3) {
            DetectedMonitorGamut::Bt2020
        } else if state.seen_adobe {
            DetectedMonitorGamut::AdobeRgb
        } else if state.seen_p3 {
            DetectedMonitorGamut::DisplayP3
        } else if state.seen_srgb {
            DetectedMonitorGamut::Srgb
        } else {
            DetectedMonitorGamut::Unknown
        };

        let can_param = state.diag.parametric_supported && state.supports_srgb_tf;
        let can_adobe = state.diag.parametric_supported
            && state.diag.supports_adobe_rgb
            && state.supports_gamma22_tf;
        let can_p3 = can_param && state.diag.supports_display_p3;
        let can_bt2020 = can_param && state.diag.supports_bt2020;

        // Match the handoff color space directly to the detected output gamut so KWin and
        // `liblcms2` always agree on a single exact color space from the first frame onward.
        state.diag.recommended_space =
            if (state.seen_bt2020 || (state.seen_adobe && state.seen_p3)) && can_bt2020 {
                DisplayColorSpace::Rec2020Srgb
            } else if state.seen_adobe && can_adobe {
                DisplayColorSpace::AdobeRgb1998
            } else if state.seen_p3 && can_p3 {
                DisplayColorSpace::DisplayP3
            } else if state.seen_srgb && !wide_seen {
                DisplayColorSpace::Srgb
            } else if can_p3 {
                DisplayColorSpace::DisplayP3
            } else if can_bt2020 {
                DisplayColorSpace::Rec2020Srgb
            } else {
                DisplayColorSpace::Srgb
            };

        state.diag.recommended_space_8bit = state.diag.recommended_space;

        state.diag
    }
}

/// Probes the current Wayland session for `wp_color_manager_v1` support.
/// Safe to call once at startup; returns default sRGB diagnostics under X11 or headless sessions.
#[must_use]
pub fn probe_wayland_color_management() -> WaylandColorDiagnostics {
    #[cfg(target_os = "linux")]
    {
        linux_impl::probe()
    }
    #[cfg(not(target_os = "linux"))]
    {
        WaylandColorDiagnostics::default()
    }
}
