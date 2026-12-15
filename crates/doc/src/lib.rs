//! Pure data model (`L1`) for **LumaPrint**: printer & media definitions, layout modes,
//! color settings, presets, templates, and JSON import/export (`EPL-Handbuch.pdf` p. 15–53).
#![forbid(unsafe_code)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unimplemented,
    clippy::todo,
    clippy::unreachable
)]

use lumaprint_cms::{RenderingIntent, SoftproofConfig, WorkingColorSpace};
pub use lumaprint_codecs::ImageMetadata;
use lumaprint_color::{AbwSettings, ColorAdjustments, Rgb8};
use lumaprint_geom::{
    BorderlessExpandLevel, DisplayUnit, FrameAlign, MarginsMm, Orientation, RectMm, SizeMm,
};
use lumaprint_i18n::tr;
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DocError {
    #[error("JSON serialization error: {0}")]
    Json(String),
    #[error(
        "preset '{0}'already exists (EPL does not overwrite existing presets; choose a new name)"
    )]
    PresetAlreadyExists(String),
    #[error("preset '{0}' not found")]
    PresetNotFound(String),
    #[error("media '{0}' not found")]
    MediaNotFound(String),
}

/// Paper feed path (`Papierzufuhr`, EPL manual p. 23–24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PaperSource {
    #[default]
    RearFeed,
    FrontFineArt,
    FrontThick,
    FrontPosterBoard,
    FrontGlossyNoRoller,
    RollPaper,
}

impl PaperSource {
    pub const ALL: [Self; 6] = [
        Self::RearFeed,
        Self::FrontFineArt,
        Self::FrontThick,
        Self::FrontPosterBoard,
        Self::FrontGlossyNoRoller,
        Self::RollPaper,
    ];

    pub fn label(self, borderless: bool) -> &'static str {
        match (self, borderless) {
            (Self::RearFeed, false) => tr!("Rear feed (sheet)"),
            (Self::RearFeed, true) => tr!("Rear feed (borderless)"),
            (Self::FrontFineArt, false) => tr!("Front feed – Fine Art"),
            (Self::FrontFineArt, true) => tr!("Front feed – Fine Art (borderless)"),
            (Self::FrontThick, false) => tr!("Front feed – Thick paper"),
            (Self::FrontThick, true) => tr!("Front feed – Thick paper (borderless)"),
            (Self::FrontPosterBoard, _) => tr!("Front feed – Poster board (straight path)"),
            (Self::FrontGlossyNoRoller, _) => tr!("Front feed – No eject roller (glossy)"),
            (Self::RollPaper, false) => tr!("Roll paper"),
            (Self::RollPaper, true) => tr!("Roll paper (borderless)"),
        }
    }

    pub const fn cups_slot_code(self) -> &'static str {
        match self {
            Self::RearFeed => "Rear",
            Self::FrontFineArt | Self::FrontThick => "FrontFineArt",
            Self::FrontPosterBoard => "FrontPosterBoard",
            Self::FrontGlossyNoRoller => "FrontGlossy",
            Self::RollPaper => "Roll",
        }
    }
}

/// Print quality mode (`Qualität`, EPL manual p. 23–24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PrintQuality {
    Draft360,
    Normal720,
    SuperFine1440x720,
    #[default]
    High1440x1440,
    MaxQuality2880x1440,
    CarbonBlack5760x1440,
}

impl PrintQuality {
    pub const ALL: [Self; 6] = [
        Self::Draft360,
        Self::Normal720,
        Self::SuperFine1440x720,
        Self::High1440x1440,
        Self::MaxQuality2880x1440,
        Self::CarbonBlack5760x1440,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Draft360 => tr!("Draft (720 x 360 dpi)"),
            Self::Normal720 => tr!("Normal / Fine (720 x 720 dpi)"),
            Self::SuperFine1440x720 => tr!("Quality / SuperFine (1440 x 720 dpi)"),
            Self::High1440x1440 => tr!("High quality / Photo (1440 x 1440 dpi)"),
            Self::MaxQuality2880x1440 => tr!("Max. quality (2880 x 1440 dpi)"),
            Self::CarbonBlack5760x1440 => tr!("Ultra quality (5760 x 1440 dpi)"),
        }
    }

    pub const fn cups_resolution_code(self) -> &'static str {
        match self {
            Self::Draft360 => "360dpi",
            Self::Normal720 => "720dpi",
            Self::SuperFine1440x720 => "1440x720dpi",
            Self::High1440x1440 => "1440x1440dpi",
            Self::MaxQuality2880x1440 => "2880x1440dpi",
            Self::CarbonBlack5760x1440 => "5760x1440dpi",
        }
    }

    /// Inverse of [`Self::cups_resolution_code`].
    pub fn from_cups_resolution_code(code: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|q| q.cups_resolution_code().eq_ignore_ascii_case(code))
    }

    /// PPD choice keywords that select this quality, in order of preference: the generic
    /// `Resolution` code first, then the `PrintQuality` keywords of `epson-p900-escpr-cups`
    /// (`Normal`, `Fine`, `High`, `Max`, `CarbonBlack`).
    pub const fn ppd_choice_aliases(self) -> &'static [&'static str] {
        match self {
            Self::Draft360 => &["360dpi", "Draft", "Normal"],
            Self::Normal720 => &["720dpi", "720x720dpi", "Normal"],
            Self::SuperFine1440x720 => &["1440x720dpi", "Fine", "SuperFine"],
            Self::High1440x1440 => &["1440x1440dpi", "1440dpi", "High", "Photo"],
            Self::MaxQuality2880x1440 => &["2880x1440dpi", "Max", "SuperPhoto"],
            Self::CarbonBlack5760x1440 => &["5760x1440dpi", "CarbonBlack"],
        }
    }
}

/// Standard Fine-Art Media Type specification with ICC profile association hints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaTypeSpec {
    pub key: &'static str,
    pub name: &'static str,
    pub mac_icc_filename: &'static str,
    pub win_icc_filename: &'static str,
    pub uses_matte_black: bool,
    pub supports_carbon_black: bool,
    pub supports_black_enhance_overcoat: bool,
    pub supports_gloss_smoothing: bool,
    pub default_feed: PaperSource,
}

/// Built-in reference table of Fine-Art & Photo media types.
pub const MEDIA_TYPES: &[MediaTypeSpec] = &[
    MediaTypeSpec {
        key: "PremiumGlossy",
        name: "Premium Glossy Photo Paper",
        mac_icc_filename: "mac_Epson_SC-P900_700_EpsonPremiumGlossy.icc",
        win_icc_filename: "win_EE2NE_04.ICC",
        uses_matte_black: false,
        supports_carbon_black: true,
        supports_black_enhance_overcoat: true,
        supports_gloss_smoothing: true,
        default_feed: PaperSource::RearFeed,
    },
    MediaTypeSpec {
        key: "PremiumSemigloss",
        name: "Premium Semigloss Photo Paper",
        mac_icc_filename: "mac_Epson_SC-P900_700_EpsonPremiumSemigloss.icc",
        win_icc_filename: "win_EE2NE_05.ICC",
        uses_matte_black: false,
        supports_carbon_black: true,
        supports_black_enhance_overcoat: true,
        supports_gloss_smoothing: true,
        default_feed: PaperSource::RearFeed,
    },
    MediaTypeSpec {
        key: "PremiumLuster",
        name: "Premium Luster Photo Paper",
        mac_icc_filename: "mac_Epson_SC-P900_700_PremiumLusterPhotoPaper.icc",
        win_icc_filename: "win_EE2NE_08.ICC",
        uses_matte_black: false,
        supports_carbon_black: true,
        supports_black_enhance_overcoat: true,
        supports_gloss_smoothing: true,
        default_feed: PaperSource::RearFeed,
    },
    MediaTypeSpec {
        key: "PhotoPaperGlossy",
        name: "Photo Paper Glossy",
        mac_icc_filename: "mac_Epson_SC-P900_700_PhotoPaperGlossy.icc",
        win_icc_filename: "win_EE2NE_07.ICC",
        uses_matte_black: false,
        supports_carbon_black: true,
        supports_black_enhance_overcoat: true,
        supports_gloss_smoothing: true,
        default_feed: PaperSource::RearFeed,
    },
    MediaTypeSpec {
        key: "Baryta",
        name: "Traditional Photo Paper / Baryta",
        mac_icc_filename: "mac_Epson_SC-P900_700_Baryta.icc",
        win_icc_filename: "win_EE2NE_01.ICC",
        uses_matte_black: false,
        supports_carbon_black: true,
        supports_black_enhance_overcoat: true,
        supports_gloss_smoothing: true,
        default_feed: PaperSource::RearFeed,
    },
    MediaTypeSpec {
        key: "ProofingWhiteSemimatte",
        name: "Proofing Paper White Semimatte",
        mac_icc_filename: "mac_Epson_SC-P900_700_ProofingPaperWhiteSemimatte.icc",
        win_icc_filename: "win_EE2NE_14.ICC",
        uses_matte_black: false,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::RearFeed,
    },
    MediaTypeSpec {
        key: "VelvetFineArt",
        name: "Velvet Fine Art Paper",
        mac_icc_filename: "mac_Epson_SC-P900_700_VelvetFineArtPaper.icc",
        win_icc_filename: "win_EE2NE_11.ICC",
        uses_matte_black: true,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::FrontFineArt,
    },
    MediaTypeSpec {
        key: "UltraSmoothFineArt",
        name: "UltraSmooth Fine Art Paper",
        mac_icc_filename: "mac_Epson_SC-P900_700_UltraSmoothFineArtPaper.icc",
        win_icc_filename: "win_EE2NE_10.ICC",
        uses_matte_black: true,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::FrontFineArt,
    },
    MediaTypeSpec {
        key: "WatercolorRadiantWhite",
        name: "Watercolor Paper – Radiant White",
        mac_icc_filename: "mac_Epson_SC-P900_700_WatercolorPaperRadiantWhite.icc",
        win_icc_filename: "win_EE2NE_13.ICC",
        uses_matte_black: true,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::FrontFineArt,
    },
    MediaTypeSpec {
        key: "FineArtMatte",
        name: "Fine Art Matte",
        mac_icc_filename: "mac_Epson_SC-P900_700_FineArtMatte.icc",
        win_icc_filename: "win_EE2NE_06.ICC",
        uses_matte_black: true,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::FrontFineArt,
    },
    MediaTypeSpec {
        key: "Washi",
        name: "Washi (Japanese Fine Art)",
        mac_icc_filename: "mac_Epson_SC-P900_700_Washi.icc",
        win_icc_filename: "win_EE2NE_12.ICC",
        uses_matte_black: true,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::RearFeed,
    },
    MediaTypeSpec {
        key: "ArchivalMatte",
        name: "Archival Matte / Enhanced Matte",
        mac_icc_filename: "mac_Epson_SC-P900_700_ArchivalMattePaper.icc",
        win_icc_filename: "win_EE2NE_00.ICC",
        uses_matte_black: true,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::RearFeed,
    },
    MediaTypeSpec {
        key: "PhotoQualityInkJet",
        name: "Photo Quality Ink Jet",
        mac_icc_filename: "mac_Epson_SC-P900_700_Standard.icc",
        win_icc_filename: "win_EE2NE_09.ICC",
        uses_matte_black: true,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::RearFeed,
    },
    MediaTypeSpec {
        key: "CanvasSatin",
        name: "Exhibition Canvas Satin",
        mac_icc_filename: "mac_Epson_SC-P900_700_CanvasSatin.icc",
        win_icc_filename: "win_EE2NE_03.ICC",
        uses_matte_black: false,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::FrontFineArt,
    },
    MediaTypeSpec {
        key: "CanvasMatte",
        name: "Exhibition Canvas Matte",
        mac_icc_filename: "mac_Epson_SC-P900_700_CanvasMatte.icc",
        win_icc_filename: "win_EE2NE_02.ICC",
        uses_matte_black: true,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::FrontFineArt,
    },
    MediaTypeSpec {
        key: "ValueGlossy",
        name: "Value Glossy Photo Paper",
        mac_icc_filename: "mac_Epson_SC-P900_700_PhotoPaperGlossy.icc",
        win_icc_filename: "win_EE2NE_07.ICC",
        uses_matte_black: false,
        supports_carbon_black: true,
        supports_black_enhance_overcoat: true,
        supports_gloss_smoothing: true,
        default_feed: PaperSource::RearFeed,
    },
    MediaTypeSpec {
        key: "PhotoThick",
        name: "Photo Thick / Posterboard",
        mac_icc_filename: "mac_Epson_SC-P900_700_EpsonPremiumGlossy.icc",
        win_icc_filename: "win_EE2NE_04.ICC",
        uses_matte_black: false,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::FrontPosterBoard,
    },
    MediaTypeSpec {
        key: "PlainPaper",
        name: "Normalpapier (Plain Paper)",
        mac_icc_filename: "mac_Epson_SC-P900_700_Standard.icc",
        win_icc_filename: "win_EE2NE_09.ICC",
        uses_matte_black: true,
        supports_carbon_black: false,
        supports_black_enhance_overcoat: false,
        supports_gloss_smoothing: false,
        default_feed: PaperSource::RearFeed,
    },
];

pub fn find_media_type(key: &str) -> Option<&'static MediaTypeSpec> {
    MEDIA_TYPES.iter().find(|m| m.key.eq_ignore_ascii_case(key))
}

/// Platen gap setting for Custom Media.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PlatenGap {
    Narrow,
    #[default]
    Standard,
    Wide,
    Wider,
}

/// User-defined Custom Media entry (`Benutzerdefinierte Medien bearbeiten`, EPL manual p. 41–42),
/// compatible with `custom_media.json` and dynamic `lp -o` driver flags (`UserMediaID`, `PrintDuty`, `DryingTime`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomMediaSpec {
    #[serde(default)]
    pub key: String,
    pub name: String,
    pub base_media_key: String,
    /// Optional NVRAM slot (`0` = on-the-fly without slot, `1..=30` or `1901..=1930` = printer NVRAM slot `ESC q setl`).
    #[serde(default)]
    pub user_media_id: u32,
    pub icc_profile_path: Option<String>,
    pub thickness_mm: f64,
    pub platen_gap: PlatenGap,
    pub drying_time_sec: f64,
    /// Ink duty adjustment (`-50` .. `+50` %, `ESC p setq`).
    pub ink_duty_percent: i32,
    /// Paper feed adjustment (`-1.0` .. `+1.0` %).
    pub paper_feed_offset_percent: f64,
    /// Bottom edge print quality priority (`ESC m seti`).
    #[serde(default)]
    pub bottom_edge_priority: bool,
    /// Rubbing reduction (`0..=65535`, `ESC m seti`).
    #[serde(default)]
    pub rubbing_reduction: u16,
}

impl Default for CustomMediaSpec {
    fn default() -> Self {
        Self {
            key: String::from("CustomSlot01_HahnemuehlePhotoRag"),
            name: String::from("Hahnemühle Photo Rag 308"),
            base_media_key: String::from("VelvetFineArt"),
            user_media_id: 1901,
            icc_profile_path: None,
            thickness_mm: 0.48,
            platen_gap: PlatenGap::Wide,
            drying_time_sec: 1.0,
            ink_duty_percent: 0,
            paper_feed_offset_percent: 0.0,
            bottom_edge_priority: false,
            rubbing_reduction: 0,
        }
    }
}

/// Detailed printer settings (`Detaillierte Einstellungen`, EPL manual p. 24).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DetailedPrinterSettings {
    /// Schwarzverstärkende Beschichtung (`Black Enhance Overcoat`).
    pub black_enhance_overcoat: bool,
    /// Glanzglättung-Modus (`Gloss Smoothing`).
    pub gloss_smoothing: bool,
    /// Priorisiert Druckqualität Unterkante (`Bottom Edge Print Quality Priority`).
    pub bottom_edge_priority: bool,
    /// App-Papiereinstellungen anwenden (`Override Printer Panel Settings`).
    pub apply_app_paper_settings: bool,
    /// 4×4 Bayer dithering when reducing the 16-bit sheet to the 8-bit spool PNG. Off = plain
    /// rounding: 8-bit sources pass bit-exact (comparable with Epson Print Layout) and the spool
    /// file compresses much better, at the risk of banding in smooth gradients.
    /// Only honoured while [`SPOOL_DITHERING_OPTION`] is enabled.
    #[serde(default)]
    pub spool_dithering: bool,
}

/// Enables the spool dithering option (`DetailedPrinterSettings::spool_dithering`) in engine and GUI.
/// Disabled because test prints of gray ramps showed no visible difference to plain rounding;
/// set to `true` to bring the "Dithering" checkbox back.
pub const SPOOL_DITHERING_OPTION: bool = false;

impl Default for DetailedPrinterSettings {
    fn default() -> Self {
        Self {
            black_enhance_overcoat: false,
            gloss_smoothing: false,
            bottom_edge_priority: false,
            apply_app_paper_settings: true,
            spool_dithering: false,
        }
    }
}

/// Printer & Media configuration section (`Druckereinstellungen`, EPL manual p. 23–24).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrinterSettings {
    /// Selected CUPS queue name (e.g. `"Epson_SC_P900"`, or `"file-export"`).
    pub printer_queue: String,
    pub media_key: String,
    pub paper_size_key: String,
    pub input_slot_key: String,
    pub resolution_key: String,
    /// Custom paper dimensions if `paper_size_key == "Custom"`.
    pub custom_paper_size_mm: SizeMm,
    /// Exact `(paper_size_key, SizeMm)` read from the active printer PPD's `*PaperDimension`
    /// so driver-specific sizes (e.g. Gutenprint `SuperB` = 13×19 in = 330.2×482.6 mm) are not
    /// overridden by built-in approximations.
    #[serde(default)]
    pub ppd_paper_size_mm: Option<(String, SizeMm)>,
    /// Roll paper width in `mm` (`431.8` = 17 in, `329.0` = 13 in).
    pub roll_width_mm: f64,
    pub paper_source: PaperSource,
    pub borderless: bool,
    pub quality: PrintQuality,
    pub detailed: DetailedPrinterSettings,
    pub copies: u32,
}

impl Default for PrinterSettings {
    fn default() -> Self {
        Self {
            printer_queue: String::from("file-export"),
            media_key: String::from("PremiumGlossy"),
            paper_size_key: String::from("A4"),
            input_slot_key: String::from("Rear"),
            resolution_key: String::from("1440x1440dpi"),
            custom_paper_size_mm: SizeMm {
                width_mm: 210.0,
                height_mm: 297.0,
            },
            ppd_paper_size_mm: None,
            roll_width_mm: 431.8,
            paper_source: PaperSource::RearFeed,
            borderless: false,
            quality: PrintQuality::High1440x1440,
            detailed: DetailedPrinterSettings::default(),
            copies: 1,
        }
    }
}

/// Changes of the printer settings shared by LumaPrint and LumaZine (no colour management, no
/// printer lookup: the caller passes what the selected CUPS queue offers).
impl PrinterSettings {
    /// A newly selected queue with the defaults of its driver.
    pub fn select_queue(
        &mut self,
        queue: String,
        page_size: String,
        media_type: String,
        input_slot: String,
        resolution: String,
    ) {
        self.printer_queue = queue;
        self.paper_size_key = page_size;
        self.media_key = media_type;
        self.input_slot_key = input_slot;
        self.resolution_key = resolution;
    }

    /// A built-in media type: its key and default paper feed.
    pub fn set_builtin_media(&mut self, media: &MediaTypeSpec) {
        self.media_key = media.key.to_string();
        self.paper_source = media.default_feed;
        self.input_slot_key = media.default_feed.cups_slot_code().to_string();
    }

    /// Paper source and borderless flag (the slot follows a changed or missing source).
    pub fn set_paper_source(&mut self, source: PaperSource, borderless: bool) {
        if self.paper_source != source || self.input_slot_key.is_empty() {
            self.input_slot_key = source.cups_slot_code().to_string();
        }
        self.paper_source = source;
        self.borderless = borderless;
    }

    /// A PPD `InputSlot` choice; the paper source follows it.
    pub fn set_input_slot_key(&mut self, slot: String) {
        self.paper_source = match slot.to_ascii_lowercase().as_str() {
            "roll" => PaperSource::RollPaper,
            "frontposterboard" => PaperSource::FrontPosterBoard,
            "frontthick" => PaperSource::FrontThick,
            "frontnoejectroller" | "frontglossy" => PaperSource::FrontGlossyNoRoller,
            "frontfineart" => PaperSource::FrontFineArt,
            _ => PaperSource::RearFeed,
        };
        self.input_slot_key = slot;
    }

    /// A generic print quality (without PPD): quality and its resolution code.
    pub fn set_print_quality(&mut self, quality: PrintQuality) {
        self.quality = quality;
        self.resolution_key = quality.cups_resolution_code().to_string();
    }

    /// Drops what the media `base_media_key` cannot do: Carbon Black quality (falls back to
    /// `fallback_resolution()`, a PPD resolution of the queue), Black Enhance Overcoat, gloss
    /// smoothing. Unknown media change nothing.
    pub fn apply_media_constraints(
        &mut self,
        base_media_key: &str,
        fallback_resolution: impl FnOnce() -> String,
    ) {
        let Some(media) = find_media_type(base_media_key) else {
            return;
        };
        if !media.supports_carbon_black {
            if self.quality == PrintQuality::CarbonBlack5760x1440 {
                self.quality = PrintQuality::MaxQuality2880x1440;
            }
            if self.resolution_key.eq_ignore_ascii_case("CarbonBlack") {
                self.resolution_key = fallback_resolution();
            }
        }
        if !media.supports_black_enhance_overcoat {
            self.detailed.black_enhance_overcoat = false;
        }
        if !media.supports_gloss_smoothing {
            self.detailed.gloss_smoothing = false;
        }
    }
}

/// Centering mode in Standard layout (`Zentrieren`, EPL manual p. 25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum CenteringMode {
    None,
    #[default]
    Center,
    Vertical,
    Horizontal,
}

impl CenteringMode {
    pub const ALL: [Self; 4] = [Self::None, Self::Center, Self::Vertical, Self::Horizontal];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => tr!("None (free placement)"),
            Self::Center => tr!("Center (horizontal & vertical)"),
            Self::Vertical => tr!("Centered vertically"),
            Self::Horizontal => tr!("Centered horizontally"),
        }
    }
}

/// Criterion for Standard layout (`Ränder` vs. `Bildgröße` vs. fester `Rahmen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SizingCriterion {
    #[default]
    Margin,
    ImageSize,
    /// Fixed target frame (e.g. `8 × 10 in` or `10 × 10 cm`): frame dimensions stay fixed
    /// regardless of the image's aspect ratio, and the image is placed inside via Fit / Fill + Pan.
    Frame,
}

/// Border frame line around an image (`Rahmenlinie`, EPL manual p. 25).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FrameLineSpec {
    pub enabled: bool,
    pub color: Rgb8,
    pub thickness_mm: f64,
}

impl Default for FrameLineSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            color: Rgb8::BLACK,
            thickness_mm: 0.4,
        }
    }
}

/// Optional Fine-Art Passepartout Signature / Edition text below the image (Pro feature).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SignatureSpec {
    pub enabled: bool,
    pub left_text: String,
    pub right_text: String,
}

/// Standard single-image layout settings (`Standard`, EPL manual p. 25).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StandardLayoutSpec {
    pub orientation: Orientation,
    pub borderless_expand: BorderlessExpandLevel,
    /// `Skalierung anpassen` (fit/fill image to paper/margins).
    pub fit_to_scale: bool,
    pub centering: CenteringMode,
    pub criterion: SizingCriterion,
    pub margins_mm: MarginsMm,
    pub manual_rect_mm: RectMm,
    pub keep_aspect_ratio: bool,
    pub margin_color_enabled: bool,
    pub margin_color: Rgb8,
    pub frame_line: FrameLineSpec,
    pub signature: SignatureSpec,
}

impl Default for StandardLayoutSpec {
    fn default() -> Self {
        Self {
            orientation: Orientation::Portrait,
            borderless_expand: BorderlessExpandLevel::Standard,
            fit_to_scale: false,
            centering: CenteringMode::Center,
            criterion: SizingCriterion::Margin,
            margins_mm: MarginsMm::uniform(15.0),
            manual_rect_mm: RectMm::new(15.0, 15.0, 180.0, 267.0),
            keep_aspect_ratio: true,
            margin_color_enabled: false,
            margin_color: Rgb8::WHITE,
            frame_line: FrameLineSpec::default(),
            signature: SignatureSpec::default(),
        }
    }
}

/// Panorama layout settings (`Panorama`, EPL manual p. 26).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PanoramaLayoutSpec {
    pub orientation: Orientation,
    pub borderless_expand: BorderlessExpandLevel,
    pub fit_paper_short_edge: bool,
    pub print_width_mm: f64,
    pub margin_mm: f64,
}

impl Default for PanoramaLayoutSpec {
    fn default() -> Self {
        Self {
            orientation: Orientation::Landscape,
            borderless_expand: BorderlessExpandLevel::Standard,
            fit_paper_short_edge: true,
            print_width_mm: 420.0,
            margin_mm: 10.0,
        }
    }
}

/// Gallery Wrap side-fold effect (`Effekt`, EPL manual p. 27).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GalleryWrapEffect {
    /// `Kein` — side folds stay unprinted.
    None,
    /// `Farbe` — side folds filled with solid color.
    SolidColor(Rgb8),
    /// `Bild spiegeln` — mirrors image at fold lines.
    #[default]
    MirrorImage,
    /// `Spiegelbild (Schattierungen)` — mirrors image with Gaussian blur (`0..=100`%).
    MirrorShaded { blur_percent: u8 },
    /// `Wrap Bild` — extends image across the side folds.
    WrapImage,
    /// `Wrap Bild (Schattierungen)` — extends image across folds with blur (`0..=100`%).
    WrapShaded { blur_percent: u8 },
}

impl GalleryWrapEffect {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => tr!("None (white edge)"),
            Self::SolidColor(_) => tr!("Color"),
            Self::MirrorImage => tr!("Mirror image"),
            Self::MirrorShaded { .. } => tr!("Mirrored image (shading / blur)"),
            Self::WrapImage => tr!("Wrap image"),
            Self::WrapShaded { .. } => tr!("Wrap image (shading / blur)"),
        }
    }
}

/// Gallery Wrap layout settings (`Gallerie Wrap`, EPL manual p. 26–27).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GalleryWrapSpec {
    /// Front face dimensions of the wooden stretcher frame (`Leinwandgröße`).
    pub canvas_size_mm: SizeMm,
    /// Stretcher bar depth (`Dicke`, e.g., `20.0` or `38.0` mm).
    pub thickness_mm: f64,
    /// Back-fold extension (`Erweiterung`, `0.0 ..= 12.7` mm, EPL manual p. 27).
    pub back_extension_mm: f64,
    /// Corner fold/cut marks (`Schnittmarkierung`).
    pub cut_marks: bool,
    pub effect: GalleryWrapEffect,
}

impl Default for GalleryWrapSpec {
    fn default() -> Self {
        Self {
            canvas_size_mm: SizeMm {
                width_mm: 140.0,
                height_mm: 200.0,
            },
            thickness_mm: 20.0,
            back_extension_mm: 5.0,
            cut_marks: true,
            effect: GalleryWrapEffect::MirrorShaded { blur_percent: 35 },
        }
    }
}

impl GalleryWrapSpec {
    /// Total border added on each of the 4 sides (`Dicke + Erweiterung`).
    pub fn total_wrap_each_side_mm(&self) -> f64 {
        (self.thickness_mm.max(0.0)) + (self.back_extension_mm.clamp(0.0, 12.7))
    }

    /// Required minimum paper size (`Erforderl. Format`, EPL manual p. 27).
    pub fn required_paper_size_mm(&self) -> SizeMm {
        let add = 2.0 * self.total_wrap_each_side_mm();
        SizeMm {
            width_mm: self.canvas_size_mm.width_mm + add,
            height_mm: self.canvas_size_mm.height_mm + add,
        }
    }
}

/// Caption printed below each slot in Template mode (`Bildunterschrift`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SlotCaptionMode {
    #[default]
    None,
    Filename,
    NumberAndFilename,
    DimensionsAndPpi,
}

impl SlotCaptionMode {
    pub const ALL: [Self; 4] = [
        Self::None,
        Self::Filename,
        Self::NumberAndFilename,
        Self::DimensionsAndPpi,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => tr!("None"),
            Self::Filename => tr!("File name"),
            Self::NumberAndFilename => tr!("Slot no. + file name (#01 …)"),
            Self::DimensionsAndPpi => tr!("Image size (mm) & resolution (ppi)"),
        }
    }
}

/// Template multi-image layout settings (`Vorlage`, EPL manual p. 28, 32–35).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateLayoutSpec {
    pub orientation: Orientation,
    pub borderless_expand: BorderlessExpandLevel,
    pub template_id: String,
    pub background_color_enabled: bool,
    pub background_color: Rgb8,
    /// `Bilder ganz anzeigen` (`true` = Fit entire image inside slot, `false` = Fill slot).
    pub show_full_images: bool,
    pub frame_line: FrameLineSpec,
    #[serde(default)]
    pub cut_marks: bool,
    #[serde(default)]
    pub caption_mode: SlotCaptionMode,
}

impl Default for TemplateLayoutSpec {
    fn default() -> Self {
        Self {
            orientation: Orientation::Portrait,
            borderless_expand: BorderlessExpandLevel::Standard,
            template_id: String::from("EPL_ThemeLayout4"),
            background_color_enabled: false,
            background_color: Rgb8::WHITE,
            show_full_images: true,
            frame_line: FrameLineSpec::default(),
            cut_marks: false,
            caption_mode: SlotCaptionMode::None,
        }
    }
}

fn default_sammel_size_mm() -> SizeMm {
    SizeMm {
        width_mm: 127.0,
        height_mm: 89.0,
    }
}

/// Multi-image Sammelbogen & Auto-Nesting layout settings (Qimage / Mirage Fine-Art RIP concept).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FreeComposerSpec {
    pub orientation: Orientation,
    pub page_margin_mm: f64,
    pub nest_gap_mm: f64,
    pub allow_rotation_in_nest: bool,
    pub cut_marks: bool,
    pub frame_line: FrameLineSpec,
    /// Default target print size (`mm`) applied to the next image placed on this Sammelbogen.
    #[serde(default = "default_sammel_size_mm")]
    pub default_size_mm: SizeMm,
    /// Optional per-slot target print size (`mm`) overriding `SourceImageEntry::composer_size_mm`.
    #[serde(default)]
    pub slot_sizes_mm: Vec<Option<SizeMm>>,
    /// Keeps the cropped image aspect ratio locked when adjusting width/height in mm.
    #[serde(default = "default_true")]
    pub keep_aspect_ratio: bool,
}

impl Default for FreeComposerSpec {
    fn default() -> Self {
        Self {
            orientation: Orientation::Portrait,
            page_margin_mm: 5.0,
            nest_gap_mm: 4.0,
            allow_rotation_in_nest: true,
            cut_marks: true,
            frame_line: FrameLineSpec::default(),
            default_size_mm: default_sammel_size_mm(),
            slot_sizes_mm: Vec::new(),
            keep_aspect_ratio: true,
        }
    }
}

impl FreeComposerSpec {
    /// Returns the effective target size (`mm`) for `slot_index`, falling back to `img.composer_size_mm`.
    pub fn effective_slot_size_mm(&self, slot_index: usize, img: &SourceImageEntry) -> SizeMm {
        self.slot_sizes_mm
            .get(slot_index)
            .copied()
            .flatten()
            .unwrap_or(img.composer_size_mm)
    }
}

/// Active layout mode (`Layout-Einstellungen -> Typ`, EPL manual p. 25–28).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LayoutMode {
    Standard(StandardLayoutSpec),
    Panorama(PanoramaLayoutSpec),
    GalleryWrap(GalleryWrapSpec),
    Template(TemplateLayoutSpec),
    FreeComposer(FreeComposerSpec),
}

impl Default for LayoutMode {
    fn default() -> Self {
        Self::Standard(StandardLayoutSpec::default())
    }
}

impl LayoutMode {
    pub fn kind_label(&self) -> &'static str {
        match self {
            Self::Standard(_) => tr!("Standard (single image)"),
            Self::Panorama(_) => tr!("Panorama (roll paper / banner)"),
            Self::GalleryWrap(_) => tr!("Gallery Wrap (canvas stretcher frame)"),
            Self::Template(_) => tr!("Template (multiple images)"),
            Self::FreeComposer(_) => tr!("Gang sheet (auto nesting)"),
        }
    }
}

fn default_one_f64() -> f64 {
    1.0
}

/// Non-destructive image crop, rotation, mirror, fit/fill mode, and in-slot zoom/pan (`Bildbeschnitt`, EPL manual p. 15, 43).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CropSpec {
    /// Normalized crop rectangle `[x0, y0, width, height]` in `0.0..=1.0`.
    pub norm_x: f64,
    pub norm_y: f64,
    pub norm_w: f64,
    pub norm_h: f64,
    /// Rotation in 90-degree steps (`0, 90, 180, 270`).
    pub rotation_deg: u16,
    /// Horizontal mirror (`Horizontal spiegeln`).
    #[serde(default)]
    pub flip_horizontal: bool,
    /// Vertical mirror (`Vertikal spiegeln`).
    #[serde(default)]
    pub flip_vertical: bool,
    /// `false` = `Bild einpassen` (Fit, default), `true` = `Fläche ausfüllen` (Fill).
    #[serde(default)]
    pub fill_slot: bool,
    /// In-slot zoom multiplier (`1.0..=8.0`, controlled via `Shift + Mausrad`).
    #[serde(default = "default_one_f64")]
    pub slot_zoom: f64,
    /// Normalized horizontal pan offset (`-1.0..=1.0`, controlled via `Shift + Linksklick`).
    #[serde(default)]
    pub pan_x: f64,
    /// Normalized vertical pan offset (`-1.0..=1.0`, controlled via `Shift + Linksklick`).
    #[serde(default)]
    pub pan_y: f64,
    /// Position of a fitted image that does not fill its slot (default: centered).
    #[serde(default)]
    pub align: FrameAlign,
}

impl CropSpec {
    /// Largest share of the image that one edge may crop away (the rest stays visible).
    pub const MAX_EDGE_CROP: f64 = 0.45;

    /// Crop rectangle `[x0, y0, width, height]` clamped to the image, exactly as it is
    /// rendered. Layout (aspect ratio) and render must both use this, otherwise a rectangle
    /// reaching past the image edge would be cut in one and not the other (distortion).
    #[must_use]
    pub fn source_rect(&self) -> [f64; 4] {
        let x = self.norm_x.clamp(0.0, 0.95);
        let y = self.norm_y.clamp(0.0, 0.95);
        let w = self.norm_w.clamp(0.05, 1.0).min(1.0 - x).max(1e-4);
        let h = self.norm_h.clamp(0.05, 1.0).min(1.0 - y).max(1e-4);
        [x, y, w, h]
    }

    /// Cropped share per edge `[left, top, right, bottom]` (`0.0` = uncropped).
    #[must_use]
    pub fn edges(&self) -> [f64; 4] {
        let [x, y, w, h] = self.source_rect();
        [x, y, (1.0 - x - w).max(0.0), (1.0 - y - h).max(0.0)]
    }

    /// Sets the crop rectangle from the cropped share per edge `[left, top, right, bottom]`
    /// (each clamped to [`Self::MAX_EDGE_CROP`]).
    pub fn set_edges(&mut self, edges: [f64; 4]) {
        let [l, t, r, b] = edges.map(|e| e.clamp(0.0, Self::MAX_EDGE_CROP));
        self.norm_x = l;
        self.norm_y = t;
        self.norm_w = 1.0 - l - r;
        self.norm_h = 1.0 - t - b;
    }
}

impl Default for CropSpec {
    fn default() -> Self {
        Self {
            norm_x: 0.0,
            norm_y: 0.0,
            norm_w: 1.0,
            norm_h: 1.0,
            rotation_deg: 0,
            flip_horizontal: false,
            flip_vertical: false,
            fill_slot: false,
            slot_zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            align: FrameAlign::default(),
        }
    }
}

/// Source image entry in the `Bilder-Pool` (`Originalbildliste`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SourceImageEntry {
    pub id: u64,
    pub path: String,
    pub display_name: String,
    pub meta: ImageMetadata,
    pub crop: CropSpec,
    /// Target physical size (`width_mm`, `height_mm`) when placed in `FreeComposer` mode.
    pub composer_size_mm: SizeMm,
    /// Position (`x_mm`, `y_mm`) when placed in `FreeComposer` mode.
    pub composer_pos_mm: (f64, f64),
}

impl SourceImageEntry {
    /// Print size at the resolution stored in the file (`pixels / dpi`, e.g. 1600 px at 360 dpi =
    /// 112.9 mm) and the horizontal dpi. `None` if the file carries no resolution.
    pub fn original_size_mm(&self) -> Option<(SizeMm, f64)> {
        let dpi_x = self.meta.dpi_x.filter(|d| *d > 0.0)?;
        let dpi_y = self.meta.dpi_y.filter(|d| *d > 0.0).unwrap_or(dpi_x);
        let size = SizeMm {
            width_mm: f64::from(self.meta.width) / dpi_x * 25.4,
            height_mm: f64::from(self.meta.height) / dpi_y * 25.4,
        };
        Some((size, dpi_x))
    }
}

/// Color management mode (`Farbeinstellungen -> Typ`, EPL manual p. 29–31).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ColorManagementMode {
    /// `ICC-Profil verwenden` (Application manages color via LittleCMS/lumaprint-cms).
    #[default]
    UseIccProfile,
    /// `Advanced B&W Photo` (EPL manual p. 30–31).
    AdvancedBwPhoto,
    /// `Drucker verwaltet Farben` (sRGB / Adobe RGB).
    PrinterManagesColor { space: WorkingColorSpace },
    /// `Graustufen`.
    Grayscale,
    /// `Photograph (Vibrant)` / `Vibrant` (EPL manual p. 29).
    Vibrant,
    /// `Kein Farbmanagement` (Calibration / ArgyllCMS target printing mode).
    NoColorAdjustment,
}

impl ColorManagementMode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::UseIccProfile => tr!("Color-managed (ICC paper profile)"),
            Self::AdvancedBwPhoto => tr!("Black & white (Advanced B&W)"),
            Self::PrinterManagesColor { .. } => tr!("Printer automatic"),
            Self::Grayscale => tr!("Grayscale"),
            Self::Vibrant => "Photograph (Vibrant)",
            Self::NoColorAdjustment => tr!("Calibration (no color management)"),
        }
    }
}

/// Output sharpening level for compensating print dot-gain (Qimage / Lightroom Pro concept).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum OutputSharpening {
    #[default]
    Off,
    Low,
    Standard,
    High,
}

impl OutputSharpening {
    pub const ALL: [Self; 4] = [Self::Off, Self::Low, Self::Standard, Self::High];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => tr!("Off (1:1 original)"),
            Self::Low => tr!("Low"),
            Self::Standard => tr!("Standard (recommended)"),
            Self::High => tr!("High (matte fine art paper)"),
        }
    }
}

/// Target monitor color space mode for Wayland / KWin 6.x Wide-Gamut output (`wp_color_manager_v1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum DisplayColorSpaceMode {
    /// Automatically match the monitor's preferred color gamut via Wayland `wp_color_manager_v1`.
    #[default]
    AutoWayland,
    /// Standard sRGB (IEC 61966-2-1).
    Srgb,
    /// Display P3 (Wide Gamut, SMPTE EG 432-1).
    DisplayP3,
    /// Adobe RGB (1998) (Wide Gamut Photo Monitor, ISO 12640-4).
    AdobeRgb1998,
}

impl DisplayColorSpaceMode {
    pub const ALL: [Self; 4] = [
        Self::AutoWayland,
        Self::DisplayP3,
        Self::AdobeRgb1998,
        Self::Srgb,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::AutoWayland => tr!("Automatic (Wayland / KWin)"),
            Self::DisplayP3 => "Display P3 (Wide Gamut)",
            Self::AdobeRgb1998 => "Adobe RGB (1998) (Wide Gamut)",
            Self::Srgb => "sRGB (Standard)",
        }
    }
}

/// Complete Color & Output Processing configuration (`Farbeinstellungen`, EPL manual p. 29–31).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColorSettings {
    pub mode: ColorManagementMode,
    /// `false` = `Normal` (simplified automatic settings), `true` = `Erweitert` (full manual control, ABW, calibration).
    #[serde(default)]
    pub advanced_mode: bool,
    /// `true` = `Automatische Auswahl` (uses the ICC profile of the selected media type).
    pub auto_select_icc_for_media: bool,
    pub custom_icc_profile_path: Option<String>,
    pub rendering_intent: RenderingIntent,
    pub black_point_compensation: bool,
    pub abw: AbwSettings,
    pub adjustments: ColorAdjustments,
    pub output_sharpening: OutputSharpening,
    pub softproof: SoftproofConfig,
    /// User-selected monitor color space mode (`AutoWayland`, `DisplayP3`, `AdobeRgb1998`, `Srgb`).
    #[serde(default)]
    pub display_color_space: DisplayColorSpaceMode,
    /// Concrete display color space (`Srgb`, `DisplayP3`, or `AdobeRgb1998`) active for screen preview.
    #[serde(default)]
    pub resolved_display_space: WorkingColorSpace,
}

impl Default for ColorSettings {
    fn default() -> Self {
        Self {
            mode: ColorManagementMode::UseIccProfile,
            advanced_mode: false,
            auto_select_icc_for_media: true,
            custom_icc_profile_path: None,
            rendering_intent: RenderingIntent::RelativeColorimetric,
            black_point_compensation: true,
            abw: AbwSettings::default(),
            adjustments: ColorAdjustments::default(),
            output_sharpening: OutputSharpening::Off,
            softproof: SoftproofConfig::default(),
            display_color_space: DisplayColorSpaceMode::AutoWayland,
            resolved_display_space: WorkingColorSpace::Srgb,
        }
    }
}

/// Pro Test-Strip (1:1 scale slice of a large print onto a smaller sheet).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TestStripSpec {
    pub enabled: bool,
    /// Normalized region `[x, y, w, h]` (`0.0..=1.0`) of the full page to extract at 1:1 scale.
    pub norm_rect: [f64; 4],
}

impl Default for TestStripSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            norm_rect: [0.25, 0.35, 0.50, 0.20],
        }
    }
}

/// UI workspace layout preferences (`Einstellungen -> Bildschirmanordnung`, EPL manual p. 45).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FilmstripPosition {
    #[default]
    Left,
    RightTabbed,
    Bottom,
    BottomFullWidth,
    Hidden,
}

impl FilmstripPosition {
    pub fn is_bottom(self) -> bool {
        matches!(self, Self::Bottom | Self::BottomFullWidth)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => tr!("Left edge"),
            Self::RightTabbed => tr!("Right (tab next to print settings)"),
            Self::Bottom => tr!("Below the sheet only"),
            Self::BottomFullWidth => tr!("Full width at the bottom"),
            Self::Hidden => tr!("Hidden"),
        }
    }
}

/// Dock placement for the Page List (`Bogenliste`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PageListPosition {
    /// Bottom strip inside the central Bogen area (between left and right docks).
    #[default]
    BottomInCanvas,
    /// Full-width bottom strip across the entire window width.
    BottomFullWidth,
    /// Vertical strip on the left edge.
    Left,
}

impl PageListPosition {
    pub const ALL: [Self; 3] = [Self::BottomInCanvas, Self::BottomFullWidth, Self::Left];

    pub fn label(self) -> &'static str {
        match self {
            Self::BottomInCanvas => tr!("Below the sheet only"),
            Self::BottomFullWidth => tr!("Full width at the bottom"),
            Self::Left => tr!("Left edge"),
        }
    }
}

/// Central workspace view mode (`Einzelbogen` vs. `Alle Bögen Übersicht`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum CanvasViewMode {
    #[default]
    SinglePage,
    AllPagesOverview,
}

/// Target color space / color pipeline when exporting a 16-bit print sheet to disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ExportColorSpace {
    /// Applies the active print color pipeline (ICC paper profile / ABW toning / color adjustments).
    #[default]
    PrinterPipeline,
    /// Converts placed images to standard `sRGB IEC61966-2.1` (plus non-destructive color adjustments).
    Srgb,
    /// Converts placed images to `Adobe RGB (1998)` (plus non-destructive color adjustments).
    AdobeRgb1998,
    /// Preserves raw 16-bit source pixels without color space conversion (`Unverändert / Quell-Farbraum`).
    Unchanged,
}

impl ExportColorSpace {
    pub const ALL: [Self; 4] = [
        Self::PrinterPipeline,
        Self::Srgb,
        Self::AdobeRgb1998,
        Self::Unchanged,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::PrinterPipeline => tr!("Printer ICC / color pipeline"),
            Self::Srgb => "sRGB (IEC 61966-2-1)",
            Self::AdobeRgb1998 => "Adobe RGB (1998)",
            Self::Unchanged => tr!("Unchanged (source color space)"),
        }
    }
}

/// Output file format for 16-bit sheet export (`16-Bit TIFF` vs. `16-Bit PNG`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ExportFileFormat {
    #[default]
    Tiff16,
    Png16,
}

impl ExportFileFormat {
    pub const ALL: [Self; 2] = [Self::Tiff16, Self::Png16];

    pub fn label(self) -> &'static str {
        match self {
            Self::Tiff16 => "16-Bit TIFF (.tif)",
            Self::Png16 => "16-Bit PNG (.png)",
        }
    }

    pub const fn extension(self) -> &'static str {
        match self {
            Self::Tiff16 => "tif",
            Self::Png16 => "png",
        }
    }
}

fn default_export_dpi() -> u32 {
    720
}

/// Settings for the `[ 💾 Export ]` tab in the sticky bottom dock footer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportSettings {
    /// Target export resolution in DPI (`300`, `360`, `720`, `1440`).
    #[serde(default = "default_export_dpi")]
    pub dpi: u32,
    #[serde(default)]
    pub color_space: ExportColorSpace,
    #[serde(default)]
    pub format: ExportFileFormat,
}

impl Default for ExportSettings {
    fn default() -> Self {
        Self {
            dpi: 720,
            color_space: ExportColorSpace::PrinterPipeline,
            format: ExportFileFormat::Tiff16,
        }
    }
}

impl ExportSettings {
    pub const DPI_PRESETS: [u32; 4] = [300, 360, 720, 1440];
}

/// Scope for printing or exporting sheets (`Alle Bögen` vs. `Aktueller Bogen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PrintScope {
    #[default]
    AllPages,
    CurrentPage,
}

impl PrintScope {
    pub fn label(self, total_pages: usize, active_page: usize) -> String {
        match self {
            Self::AllPages => {
                if total_pages <= 1 {
                    tr!("All sheets (1 sheet)").to_string()
                } else {
                    tr!("All sheets (1..{total_pages})", total_pages = total_pages)
                }
            }
            Self::CurrentPage => tr!(
                "Current sheet only ({page}/{total_pages})",
                page = active_page + 1,
                total_pages = total_pages
            ),
        }
    }
}

/// A single print sheet (`Bogen`) with its own layout and explicit slot assignments (`None` = empty slot).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrintSheetPage {
    pub id: u64,
    pub layout: LayoutMode,
    /// Mapping from slot index `0..25` -> `SourceImageEntry.id` (`None` = unassigned drop zone).
    pub slot_assignments: Vec<Option<u64>>,
}

impl Default for PrintSheetPage {
    fn default() -> Self {
        Self {
            id: 1,
            layout: LayoutMode::default(),
            slot_assignments: vec![None; 25],
        }
    }
}

/// Canvas surround background tone (`Hintergrundfarbe`, EPL manual p. 45).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum CanvasBackdropTone {
    #[default]
    DarkGray,
    MediumGray,
    LightGray,
    White,
}

impl CanvasBackdropTone {
    pub const ALL: [Self; 4] = [
        Self::DarkGray,
        Self::MediumGray,
        Self::LightGray,
        Self::White,
    ];

    pub fn rgb8(self) -> Rgb8 {
        match self {
            Self::DarkGray => Rgb8::new(34, 36, 40),
            Self::MediumGray => Rgb8::new(96, 98, 102),
            Self::LightGray => Rgb8::new(185, 187, 190),
            Self::White => Rgb8::new(245, 245, 247),
        }
    }
}

/// Saved user preset (`Voreinstellung speichern`, EPL manual p. 36–37).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrintPreset {
    pub name: String,
    pub printer: PrinterSettings,
    pub layout: LayoutMode,
    pub color: ColorSettings,
}

/// User-defined layout template (`Vorlage speichern / exportieren`, EPL manual p. 32–35).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayoutTemplate {
    pub id: String,
    pub name: String,
    /// Slot rectangles normalized (`0.0..=1.0`) relative to the printable area.
    pub normalized_slots: Vec<[f64; 4]>,
    /// Optional physical millimeter slots (`x_mm`, `y_mm`, `width_mm`, `height_mm` relative to top-left of paper).
    #[serde(default)]
    pub fixed_slots_mm: Vec<RectMm>,
    #[serde(default)]
    pub cut_marks: bool,
    #[serde(default)]
    pub caption_mode: SlotCaptionMode,
}

/// Complete user settings backup (`Benutzereinstellungen sichern`, EPL manual p. 46–47).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct UserSettingsBackup {
    pub presets: Vec<PrintPreset>,
    pub custom_media: Vec<CustomMediaSpec>,
    pub custom_paper_sizes: Vec<(String, SizeMm)>,
    pub custom_canvas_sizes: Vec<(String, SizeMm)>,
    pub custom_templates: Vec<LayoutTemplate>,
    pub saved_abw_tonings: Vec<(String, AbwSettings)>,
    #[serde(default)]
    pub custom_frame_colors: Vec<(String, Rgb8)>,
}

impl UserSettingsBackup {
    pub fn to_json_pretty(&self) -> Result<String, DocError> {
        serde_json::to_string_pretty(self).map_err(|e| DocError::Json(e.to_string()))
    }

    pub fn from_json_str(json: &str) -> Result<Self, DocError> {
        serde_json::from_str(json).map_err(|e| DocError::Json(e.to_string()))
    }
}

/// Settings LumaPrint keeps across restarts (`~/.config/lumaprint/settings.json`): printer, color,
/// export and view preferences, the UI theme and the user backup (presets, custom media, templates,
/// ABW tonings). Images, pages and layouts are document content and are not stored.
///
/// Missing fields fall back to the defaults, so older or partial files still load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersistentSettings {
    pub printer: PrinterSettings,
    pub color: ColorSettings,
    pub export: ExportSettings,
    pub display_unit: DisplayUnit,
    pub filmstrip_position: FilmstripPosition,
    pub page_list_position: PageListPosition,
    pub left_dock_collapsed: bool,
    pub right_dock_collapsed: bool,
    pub bottom_dock_collapsed: bool,
    pub show_slot_guides: bool,
    pub show_rulers: bool,
    pub canvas_backdrop: CanvasBackdropTone,
    pub show_settings_panel: bool,
    pub user_backup: UserSettingsBackup,
    /// UI theme name (`ThemeKind` variant, owned by the GUI crate).
    pub ui_theme: Option<String>,
    /// UI scale factor chosen in the GUI.
    pub ui_scale: Option<f32>,
    /// UI language code (`"en"`, `"de"`); `None` follows the system locale.
    pub language: Option<String>,
    /// Screen calibration for the real-size zoom: physical screen pixels per millimeter.
    pub screen_pixels_per_mm: Option<f32>,
}

impl Default for PersistentSettings {
    fn default() -> Self {
        Self::from_doc(&PrintJobDocument::default())
    }
}

impl PersistentSettings {
    /// Captures the persistent part of `doc` (UI fields stay `None`; the GUI fills them in).
    pub fn from_doc(doc: &PrintJobDocument) -> Self {
        Self {
            printer: doc.printer.clone(),
            color: doc.color.clone(),
            export: doc.export,
            display_unit: doc.display_unit,
            filmstrip_position: doc.filmstrip_position,
            page_list_position: doc.page_list_position,
            left_dock_collapsed: doc.left_dock_collapsed,
            right_dock_collapsed: doc.right_dock_collapsed,
            bottom_dock_collapsed: doc.bottom_dock_collapsed,
            show_slot_guides: doc.show_slot_guides,
            show_rulers: doc.show_rulers,
            canvas_backdrop: doc.canvas_backdrop,
            show_settings_panel: doc.show_settings_panel,
            user_backup: doc.user_backup.clone(),
            ui_theme: None,
            ui_scale: None,
            language: None,
            screen_pixels_per_mm: None,
        }
    }

    /// Writes the stored settings into `doc`, keeping the runtime-detected display color space.
    pub fn apply_to(&self, doc: &mut PrintJobDocument) {
        let resolved_display_space = doc.color.resolved_display_space;
        doc.printer = self.printer.clone();
        doc.color = self.color.clone();
        doc.color.resolved_display_space = resolved_display_space;
        doc.export = self.export;
        doc.display_unit = self.display_unit;
        doc.filmstrip_position = self.filmstrip_position;
        doc.page_list_position = self.page_list_position;
        doc.left_dock_collapsed = self.left_dock_collapsed;
        doc.right_dock_collapsed = self.right_dock_collapsed;
        doc.bottom_dock_collapsed = self.bottom_dock_collapsed;
        doc.show_slot_guides = self.show_slot_guides;
        doc.show_rulers = self.show_rulers;
        doc.canvas_backdrop = self.canvas_backdrop;
        doc.show_settings_panel = self.show_settings_panel;
        doc.user_backup = self.user_backup.clone();
    }

    pub fn to_json_pretty(&self) -> Result<String, DocError> {
        serde_json::to_string_pretty(self).map_err(|e| DocError::Json(e.to_string()))
    }

    pub fn from_json_str(json: &str) -> Result<Self, DocError> {
        serde_json::from_str(json).map_err(|e| DocError::Json(e.to_string()))
    }
}

fn default_true() -> bool {
    true
}

/// Root LumaPrint Document (`PrintJob`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrintJobDocument {
    pub printer: PrinterSettings,
    /// Layout of the currently active page (`pages[active_page_index]`).
    pub layout: LayoutMode,
    pub color: ColorSettings,
    #[serde(default)]
    pub export: ExportSettings,
    pub test_strip: TestStripSpec,
    pub display_unit: DisplayUnit,
    pub filmstrip_position: FilmstripPosition,
    #[serde(default)]
    pub page_list_position: PageListPosition,
    #[serde(default)]
    pub left_dock_collapsed: bool,
    #[serde(default)]
    pub right_dock_collapsed: bool,
    #[serde(default)]
    pub bottom_dock_collapsed: bool,
    #[serde(default)]
    pub canvas_view_mode: CanvasViewMode,
    #[serde(default)]
    pub print_scope: PrintScope,
    #[serde(default)]
    pub pool_filter_unassigned_only: bool,
    /// Shows dashed light-gray slot boundary lines on the paper sheet.
    #[serde(default = "default_true")]
    pub show_slot_guides: bool,
    /// Shows millimeter/inch rulers along the top and left edges of the paper sheet.
    #[serde(default = "default_true")]
    pub show_rulers: bool,
    pub canvas_backdrop: CanvasBackdropTone,
    pub show_settings_panel: bool,
    /// The Image Pool (`Bilder-Pool`).
    pub images: Vec<SourceImageEntry>,
    pub active_image_index: usize,
    /// Mapping from slot index -> `SourceImageEntry.id` on the currently active page.
    pub slot_assignments: Vec<Option<u64>>,
    /// Multi-page print sheets (`Bogen 1..N`).
    #[serde(default)]
    pub pages: Vec<PrintSheetPage>,
    #[serde(default)]
    pub active_page_index: usize,
    #[serde(default)]
    pub active_slot_index: usize,
    pub active_preset_name: Option<String>,
    pub user_backup: UserSettingsBackup,
}

impl Default for PrintJobDocument {
    fn default() -> Self {
        Self {
            printer: PrinterSettings::default(),
            layout: LayoutMode::default(),
            color: ColorSettings::default(),
            export: ExportSettings::default(),
            test_strip: TestStripSpec::default(),
            display_unit: DisplayUnit::Mm,
            filmstrip_position: FilmstripPosition::Left,
            page_list_position: PageListPosition::BottomInCanvas,
            left_dock_collapsed: false,
            right_dock_collapsed: false,
            bottom_dock_collapsed: false,
            canvas_view_mode: CanvasViewMode::SinglePage,
            print_scope: PrintScope::AllPages,
            pool_filter_unassigned_only: false,
            show_slot_guides: true,
            show_rulers: true,
            canvas_backdrop: CanvasBackdropTone::DarkGray,
            show_settings_panel: true,
            images: Vec::new(),
            active_image_index: 0,
            slot_assignments: vec![None; 25],
            pages: vec![PrintSheetPage::default()],
            active_page_index: 0,
            active_slot_index: 0,
            active_preset_name: None,
            user_backup: UserSettingsBackup::default(),
        }
    }
}

impl PrintJobDocument {
    /// Total number of sheets (`Bögen`), always at least `1`.
    pub fn page_count(&self) -> usize {
        self.pages.len().max(1)
    }

    /// Synchronizes `self.layout` and `self.slot_assignments` into `self.pages[self.active_page_index]`.
    pub fn sync_active_page_to_list(&mut self) {
        if self.pages.is_empty() {
            self.pages.push(PrintSheetPage {
                id: 1,
                layout: self.layout.clone(),
                slot_assignments: self.slot_assignments.clone(),
            });
            self.active_page_index = 0;
            return;
        }
        if self.active_page_index >= self.pages.len() {
            self.active_page_index = self.pages.len() - 1;
        }
        if let Some(p) = self.pages.get_mut(self.active_page_index) {
            p.layout = self.layout.clone();
            p.slot_assignments = self.slot_assignments.clone();
        }
    }

    /// Loads `self.layout` and `self.slot_assignments` from `self.pages[self.active_page_index]`.
    pub fn load_active_page_from_list(&mut self) {
        if self.pages.is_empty() {
            self.pages.push(PrintSheetPage::default());
        }
        if self.active_page_index >= self.pages.len() {
            self.active_page_index = self.pages.len() - 1;
        }
        if let Some(p) = self.pages.get(self.active_page_index) {
            self.layout = p.layout.clone();
            self.slot_assignments = p.slot_assignments.clone();
            if self.slot_assignments.len() < 25 {
                self.slot_assignments.resize(25, None);
            }
        }
    }

    /// Returns the `LayoutMode` of `page_index`.
    pub fn page_layout(&self, page_index: usize) -> &LayoutMode {
        if page_index == self.active_page_index {
            &self.layout
        } else {
            self.pages
                .get(page_index)
                .map(|p| &p.layout)
                .unwrap_or(&self.layout)
        }
    }

    /// Returns the `slot_assignments` slice of `page_index`.
    pub fn page_slots(&self, page_index: usize) -> &[Option<u64>] {
        if page_index == self.active_page_index {
            &self.slot_assignments
        } else {
            self.pages
                .get(page_index)
                .map(|p| p.slot_assignments.as_slice())
                .unwrap_or(&self.slot_assignments)
        }
    }

    /// Returns `(total_count, formatted_pages_str)` (e.g. `(2, "B1, B3")`) for `image_id` across all sheets.
    pub fn image_usage_summary(&self, image_id: u64) -> (usize, String) {
        let mut total_count = 0usize;
        let mut pages_str = Vec::new();
        for p_idx in 0..self.page_count() {
            let slots = self.page_slots(p_idx);
            let count_on_page = slots.iter().filter(|&&s| s == Some(image_id)).count();
            if count_on_page > 0 {
                total_count += count_on_page;
                pages_str.push(format!("B{}", p_idx + 1));
            }
        }
        (total_count, pages_str.join(", "))
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn crop_source_rect_stays_inside_the_image() {
        // An old crop that reaches past the bottom edge is cut the same way for layout and
        // render, so the aspect ratio matches what is drawn (no distortion).
        let crop = CropSpec {
            norm_y: 0.3,
            ..CropSpec::default()
        };
        let [_, y, _, h] = crop.source_rect();
        assert!((y + h - 1.0).abs() < 1e-9);
    }

    #[test]
    fn crop_edges_round_trip() {
        let mut crop = CropSpec::default();
        crop.set_edges([0.1, 0.2, 0.05, 0.5]);
        let e = crop.edges();
        assert!((e[0] - 0.1).abs() < 1e-9);
        assert!((e[1] - 0.2).abs() < 1e-9);
        assert!((e[2] - 0.05).abs() < 1e-9);
        // clamped to MAX_EDGE_CROP
        assert!((e[3] - CropSpec::MAX_EDGE_CROP).abs() < 1e-9);
    }

    use super::*;

    #[test]
    fn spool_dithering_defaults_off_for_older_documents() {
        let old = r#"{"black_enhance_overcoat":true,"gloss_smoothing":false,"bottom_edge_priority":false,"apply_app_paper_settings":true}"#;
        let parsed: DetailedPrinterSettings = serde_json::from_str(old).unwrap();
        assert!(!parsed.spool_dithering);
        assert!(!DetailedPrinterSettings::default().spool_dithering);
    }

    #[test]
    fn media_specs_and_gallery_wrap_calculations_are_exact() {
        let baryta = find_media_type("Baryta").unwrap();
        assert!(!baryta.uses_matte_black);
        assert!(baryta.supports_carbon_black);
        assert!(baryta.supports_black_enhance_overcoat);

        let velvet = find_media_type("VelvetFineArt").unwrap();
        assert!(velvet.uses_matte_black);
        assert_eq!(velvet.default_feed, PaperSource::FrontFineArt);

        let gw = GalleryWrapSpec {
            canvas_size_mm: SizeMm {
                width_mm: 200.0,
                height_mm: 300.0,
            },
            thickness_mm: 20.0,
            back_extension_mm: 5.0,
            cut_marks: true,
            effect: GalleryWrapEffect::MirrorImage,
        };
        let req = gw.required_paper_size_mm();
        assert!((req.width_mm - 250.0).abs() < 1e-6);
        assert!((req.height_mm - 350.0).abs() < 1e-6);
    }

    #[test]
    fn user_settings_backup_json_roundtrip() {
        let mut backup = UserSettingsBackup::default();
        backup.presets.push(PrintPreset {
            name: "Baryta A3+ Carbon Black".into(),
            printer: PrinterSettings::default(),
            layout: LayoutMode::default(),
            color: ColorSettings::default(),
        });
        let json = backup.to_json_pretty().unwrap();
        let restored = UserSettingsBackup::from_json_str(&json).unwrap();
        assert_eq!(restored, backup);
    }
}
