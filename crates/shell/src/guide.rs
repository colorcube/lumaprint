//! Where the user guide opens: the local offline HTML manual if one is installed, otherwise
//! the online manual.

use std::path::Path;

pub const ONLINE_MANUAL_URL_EN: &str = "https://colorcube.github.io/lumaprint/manual/";

pub const ONLINE_MANUAL_URL_DE: &str = "https://colorcube.github.io/lumaprint/handbuch/";

/// Resolves the local offline HTML user guide (`index.html`) matching `lang` if found under `roots`,
/// otherwise falls back to the online manual URL (`https://colorcube.github.io/lumaprint/manual/` or `/handbuch/`).
pub fn resolve_user_guide_target_in_roots(
    lang: lumaprint_i18n::Language,
    roots: &[std::path::PathBuf],
) -> String {
    let subdirs: &[&str] = match lang {
        lumaprint_i18n::Language::German => &["handbuch", "manual"],
        lumaprint_i18n::Language::English => &["manual"],
    };
    for sub in subdirs {
        let rel_site = format!("site/{sub}/index.html");
        let rel_direct = format!("{sub}/index.html");
        for root in roots {
            for rel in [&rel_site, &rel_direct] {
                let candidate = root.join(rel);
                if candidate.is_file() {
                    let abs = std::fs::canonicalize(&candidate).unwrap_or(candidate);
                    return format!("file://{}", abs.display());
                }
            }
        }
    }
    match lang {
        lumaprint_i18n::Language::German => String::from(ONLINE_MANUAL_URL_DE),
        lumaprint_i18n::Language::English => String::from(ONLINE_MANUAL_URL_EN),
    }
}

pub fn resolve_user_guide_target(lang: lumaprint_i18n::Language) -> String {
    let mut roots = Vec::new();
    if let Ok(cwd) = std::env::current_dir() {
        roots.push(cwd);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(exe_dir) = exe.parent()
    {
        roots.push(exe_dir.join("../.."));
        roots.push(exe_dir.join("../share/doc/lumaprint"));
    }
    roots.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
    if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME")
        && !xdg_data.is_empty()
    {
        roots.push(std::path::PathBuf::from(xdg_data).join("doc/lumaprint"));
    }
    if let Ok(home) = std::env::var("HOME")
        && !home.is_empty()
    {
        roots.push(std::path::PathBuf::from(home).join(".local/share/doc/lumaprint"));
    }
    roots.push(std::path::PathBuf::from("/usr/local/share/doc/lumaprint"));
    roots.push(std::path::PathBuf::from("/usr/share/doc/lumaprint"));
    resolve_user_guide_target_in_roots(lang, &roots)
}
