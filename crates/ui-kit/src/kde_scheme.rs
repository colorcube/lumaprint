//! KDE colour schemes (`.colors`) made from the egui themes, so the KDE shell offers the same
//! looks as the egui shell (Pro dark/medium/light gray, Pro light, Studio dark/light).
//!
//! The files live in `apps/lumaprint-kde/resources/color-schemes/`; the test below keeps them
//! equal to what [`kde_color_scheme`] writes (`LUMAPRINT_UPDATE_COLOR_SCHEMES=1 cargo test -p
//! lumaprint-ui-kit kde_scheme` rewrites them after a palette change).

use crate::theme::{ThemeKind, Tokens};
use egui::Color32;
use std::fmt::Write as _;

/// The themes that become KDE colour schemes, with file stem and English/German names.
pub const KDE_SCHEME_THEMES: [(ThemeKind, &str, &str, &str); 6] = [
    (
        ThemeKind::Pro,
        "LumaPrintProDark",
        "LumaPrint Pro (dark gray)",
        "LumaPrint Pro (Dunkelgrau)",
    ),
    (
        ThemeKind::ProMedium,
        "LumaPrintProMedium",
        "LumaPrint Pro (medium gray, like EPL)",
        "LumaPrint Pro (Mittelgrau, wie EPL)",
    ),
    (
        ThemeKind::ProLightGray,
        "LumaPrintProLightGray",
        "LumaPrint Pro (light gray)",
        "LumaPrint Pro (Hellgrau)",
    ),
    (
        ThemeKind::ProLight,
        "LumaPrintProLight",
        "LumaPrint Pro (light)",
        "LumaPrint Pro (Hell)",
    ),
    (
        ThemeKind::Studio,
        "LumaPrintStudioDark",
        "LumaPrint Studio (dark)",
        "LumaPrint Studio (Dunkel)",
    ),
    (
        ThemeKind::StudioLight,
        "LumaPrintStudioLight",
        "LumaPrint Studio (light)",
        "LumaPrint Studio (Hell)",
    ),
];

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |x: u8, y: u8| (f32::from(x) * (1.0 - t) + f32::from(y) * t).round() as u8;
    Color32::from_rgb(ch(a.r(), b.r()), ch(a.g(), b.g()), ch(a.b(), b.b()))
}

fn rgb(c: Color32) -> String {
    format!("{},{},{}", c.r(), c.g(), c.b())
}

/// One `[Colors:…]` group: backgrounds plus the shared foreground and decoration roles.
fn group(out: &mut String, name: &str, t: &Tokens, bg: Color32, bg_alt: Color32, fg: Color32) {
    let _ = writeln!(out, "[Colors:{name}]");
    let _ = writeln!(out, "BackgroundAlternate={}", rgb(bg_alt));
    let _ = writeln!(out, "BackgroundNormal={}", rgb(bg));
    let _ = writeln!(out, "DecorationFocus={}", rgb(t.accent));
    let _ = writeln!(out, "DecorationHover={}", rgb(mix(t.accent, t.text, 0.25)));
    let _ = writeln!(out, "ForegroundActive={}", rgb(mix(t.accent, t.text, 0.35)));
    let _ = writeln!(out, "ForegroundInactive={}", rgb(mix(fg, bg, 0.4)));
    let link = if t.is_dark() {
        Color32::from_rgb(120, 180, 255)
    } else {
        Color32::from_rgb(30, 100, 200)
    };
    let _ = writeln!(out, "ForegroundLink={}", rgb(link));
    let _ = writeln!(out, "ForegroundNegative={}", rgb(t.danger));
    let _ = writeln!(out, "ForegroundNeutral={}", rgb(t.warning));
    let _ = writeln!(out, "ForegroundNormal={}", rgb(fg));
    let _ = writeln!(out, "ForegroundPositive={}", rgb(t.success));
    let _ = writeln!(out, "ForegroundVisited={}", rgb(mix(link, t.text, 0.3)));
    out.push('\n');
}

/// The `.colors` file of `kind` (`None` for a theme without a KDE scheme).
#[must_use]
pub fn kde_color_scheme(kind: ThemeKind) -> Option<String> {
    let (_, stem, name, name_de) = KDE_SCHEME_THEMES.iter().find(|(k, ..)| *k == kind)?;
    let t = Tokens::for_kind(kind);
    let mut out = String::new();
    out.push_str(
        "# Generated from the LumaPrint egui theme by lumaprint-ui-kit (kde_scheme.rs).\n\
         # SPDX-License-Identifier: GPL-3.0-or-later\n\n",
    );
    out.push_str(
        "[ColorEffects:Disabled]\nColor=56,56,56\nColorAmount=0\nColorEffect=0\n\
         ContrastAmount=0.65\nContrastEffect=1\nIntensityAmount=0.1\nIntensityEffect=2\n\n\
         [ColorEffects:Inactive]\nChangeSelectionColor=false\nEnable=false\n\n",
    );
    group(&mut out, "Button", &t, t.card, t.card_header, t.text);
    group(&mut out, "Complementary", &t, t.chrome, t.dock, t.text);
    group(&mut out, "Header", &t, t.chrome, t.dock, t.text);
    group(
        &mut out,
        "Selection",
        &t,
        t.accent,
        t.accent_soft,
        t.accent_text,
    );
    group(&mut out, "Tooltip", &t, t.card, t.card_header, t.text);
    group(
        &mut out,
        "View",
        &t,
        t.field,
        mix(t.field, t.text, 0.04),
        t.text,
    );
    group(&mut out, "Window", &t, t.dock, t.card, t.text);
    let _ = writeln!(out, "[General]");
    let _ = writeln!(out, "ColorScheme={stem}");
    let _ = writeln!(out, "Name={name}");
    let _ = writeln!(out, "Name[de]={name_de}");
    let _ = writeln!(out, "shadeSortColumn=true\n");
    let _ = writeln!(out, "[KDE]\ncontrast=4\n");
    let _ = writeln!(out, "[WM]");
    let _ = writeln!(out, "activeBackground={}", rgb(t.chrome));
    let _ = writeln!(out, "activeBlend={}", rgb(t.chrome));
    let _ = writeln!(out, "activeForeground={}", rgb(t.text));
    let _ = writeln!(out, "inactiveBackground={}", rgb(t.chrome));
    let _ = writeln!(out, "inactiveBlend={}", rgb(t.chrome));
    let _ = writeln!(out, "inactiveForeground={}", rgb(t.text_dim));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn scheme_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/lumaprint-kde/resources/color-schemes")
    }

    #[test]
    fn kde_scheme_files_match_the_egui_themes() {
        let update = std::env::var_os("LUMAPRINT_UPDATE_COLOR_SCHEMES").is_some();
        for (kind, stem, ..) in KDE_SCHEME_THEMES {
            let text = kde_color_scheme(kind).expect("scheme");
            let path = scheme_dir().join(format!("{stem}.colors"));
            if update {
                std::fs::write(&path, &text).expect("write scheme");
            }
            let on_disk = std::fs::read_to_string(&path).unwrap_or_default();
            assert_eq!(
                on_disk, text,
                "{stem}.colors is out of date: run LUMAPRINT_UPDATE_COLOR_SCHEMES=1 cargo test -p lumaprint-ui-kit kde_scheme"
            );
        }
    }

    #[test]
    fn themes_without_a_kde_scheme_have_none() {
        assert!(kde_color_scheme(ThemeKind::BreezeDark).is_none());
        let pro = kde_color_scheme(ThemeKind::ProMedium).expect("scheme");
        assert!(
            pro.contains(
                "[Colors:Window]\nBackgroundAlternate=84,84,84\nBackgroundNormal=76,76,76"
            )
        );
        assert!(pro.contains("Name[de]=LumaPrint Pro (Mittelgrau, wie EPL)"));
    }
}
