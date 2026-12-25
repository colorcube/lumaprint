//! Minimal UI translation for LumaPrint. Source texts are English (the default language); the
//! tables in [`de`] hold the German translations. `tr!("Text")` returns the text in the current
//! language, `tr!("{count} images imported", count = n)` additionally fills named placeholders.
//!
//! The language is process-wide. Libraries translate when they create a text, so the GUI sets the
//! language once at startup (and when the user changes it); the CLI keeps the English default.

mod de;

use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    English,
    German,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::German];

    /// Language names are shown in their own language.
    pub const fn label(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::German => "Deutsch",
        }
    }

    /// Stable code for settings files.
    pub const fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::German => "de",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|l| l.code() == code)
    }

    /// From `LC_ALL` / `LC_MESSAGES` / `LANG`: German for `de*`, otherwise English.
    pub fn from_env() -> Self {
        for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
            if let Ok(value) = std::env::var(var)
                && !value.is_empty()
            {
                return if value.starts_with("de") {
                    Self::German
                } else {
                    Self::English
                };
            }
        }
        Self::English
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_language(language: Language) {
    CURRENT.store(language as u8, Ordering::Relaxed);
}

pub fn language() -> Language {
    if CURRENT.load(Ordering::Relaxed) == Language::German as u8 {
        Language::German
    } else {
        Language::English
    }
}

fn german() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| de::TABLES.iter().flat_map(|t| t.iter().copied()).collect())
}

/// German translations registered by the application, see [`set_app_translations`].
static APP_GERMAN: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();

/// Registers the German translations of an application built on the LumaPrint crates
/// (e.g. LumaZine), for texts that the LumaPrint tables do not contain. Call once at startup;
/// later calls are ignored. Texts in both tables use the LumaPrint translation.
pub fn set_app_translations(german: &'static [(&'static str, &'static str)]) {
    let _ = APP_GERMAN.set(german.iter().copied().collect());
}

/// The German translation of `english` from the LumaPrint tables or the application table.
#[must_use]
pub fn german_translation(english: &str) -> Option<&'static str> {
    german_translation_in_lumaprint(english)
        .or_else(|| APP_GERMAN.get().and_then(|m| m.get(english).copied()))
}

/// The German translation of `english` from the LumaPrint tables only (for an application's
/// translation test: app entries that LumaPrint already translates are redundant).
#[must_use]
pub fn german_translation_in_lumaprint(english: &str) -> Option<&'static str> {
    german().get(english).copied()
}

/// `english` in the current language (English if no translation exists).
pub fn tr(english: &'static str) -> &'static str {
    match language() {
        Language::English => english,
        Language::German => german_translation(english).unwrap_or(english),
    }
}

/// Like [`tr`] for texts only known at runtime.
pub fn tr_dyn(english: &str) -> String {
    match language() {
        Language::English => english.to_string(),
        Language::German => {
            german_translation(english).map_or_else(|| english.to_string(), str::to_string)
        }
    }
}

/// The text of every `tr!("…")` in Rust source `src` (escape sequences resolved), for tests
/// that check that every UI text is translated.
#[must_use]
pub fn tr_literals(src: &str) -> Vec<String> {
    let mut texts = Vec::new();
    let mut rest = src;
    while let Some(pos) = rest.find("tr!(") {
        // rustfmt may put the text on the next line: `tr!(\n    "…"`.
        rest = rest[pos + 4..].trim_start();
        let Some(after_quote) = rest.strip_prefix('"') else {
            continue;
        };
        rest = after_quote;
        let mut text = String::new();
        let mut chars = rest.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => break,
                '\\' => match chars.next() {
                    Some('n') => text.push('\n'),
                    Some('\n') => {
                        // Line continuation: skip the leading whitespace of the next line.
                        let skipped: String =
                            chars.clone().take_while(|c| c.is_whitespace()).collect();
                        for _ in skipped.chars() {
                            chars.next();
                        }
                    }
                    Some(other) => text.push(other),
                    None => break,
                },
                _ => text.push(c),
            }
        }
        texts.push(text);
    }
    texts
}

/// Replaces `{name}` placeholders in `template`.
pub fn fill(template: &str, args: &[(&str, String)]) -> String {
    let mut out = template.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), value);
    }
    out
}

/// Decimal separator for formatting numbers according to the user's numeric locale.
///
/// Queries `locale decimal_point` once and falls back to parsing `LC_ALL` / `LC_NUMERIC` / `LANG`.
#[must_use]
pub fn decimal_separator() -> char {
    static SEP: OnceLock<char> = OnceLock::new();
    *SEP.get_or_init(detect_decimal_separator)
}

/// Formats a decimal string that uses ASCII `.` (e.g. from `format!("{v:.1}")`)
/// with the active locale's [`decimal_separator`].
#[must_use]
pub fn localize_decimal(text: String) -> String {
    match decimal_separator() {
        '.' => text,
        sep => {
            let mut buf = [0_u8; 4];
            text.replace('.', sep.encode_utf8(&mut buf))
        }
    }
}

fn detect_decimal_separator() -> char {
    if let Ok(output) = std::process::Command::new("locale")
        .arg("decimal_point")
        .output()
        && output.status.success()
        && let Ok(text) = std::str::from_utf8(&output.stdout)
    {
        let trimmed = text.trim_end_matches(['\r', '\n']);
        let mut chars = trimmed.chars();
        if let (Some(ch), None) = (chars.next(), chars.next())
            && !ch.is_whitespace()
        {
            return ch;
        }
    }

    for var in ["LC_ALL", "LC_NUMERIC", "LANG"] {
        if let Ok(value) = std::env::var(var)
            && !value.is_empty()
        {
            return decimal_separator_from_locale(&value);
        }
    }

    match Language::from_env() {
        Language::German => ',',
        Language::English => '.',
    }
}

/// Infers the decimal separator (`.` or `,`) from a POSIX locale string such as
/// `en_US.UTF-8`, `de_DE.UTF-8`, `de_CH.UTF-8`, or `C`.
#[must_use]
pub fn decimal_separator_from_locale(locale: &str) -> char {
    let base = locale.trim().split(['.', '@']).next().unwrap_or_default();
    if base.is_empty() || base.eq_ignore_ascii_case("C") || base.eq_ignore_ascii_case("POSIX") {
        return '.';
    }

    let (lang_raw, region_raw) = base
        .split_once(['_', '-'])
        .map_or((base, None), |(l, r)| (l, Some(r)));
    let lang = lang_raw.to_ascii_lowercase();
    let region = region_raw.map(str::to_ascii_uppercase);

    if let Some(reg) = region.as_deref() {
        // Regions that use '.' despite a comma-default language (e.g. de_CH, es_MX).
        if reg == "CH"
            || (lang == "es"
                && matches!(
                    reg,
                    "DO" | "GT" | "HN" | "MX" | "NI" | "PA" | "PR" | "SV" | "US"
                ))
        {
            return '.';
        }
        // English locales in comma-decimal regions (e.g. en_DE, en_DK).
        if lang == "en"
            && matches!(
                reg,
                "AT" | "BE"
                    | "DE"
                    | "DK"
                    | "ES"
                    | "FI"
                    | "FR"
                    | "IT"
                    | "NL"
                    | "NO"
                    | "PL"
                    | "PT"
                    | "SE"
                    | "ZA"
            )
        {
            return ',';
        }
    }

    if matches!(
        lang.as_str(),
        "af" | "az"
            | "be"
            | "bg"
            | "bs"
            | "ca"
            | "cs"
            | "da"
            | "de"
            | "el"
            | "es"
            | "et"
            | "eu"
            | "fi"
            | "fo"
            | "fr"
            | "gl"
            | "hr"
            | "hu"
            | "id"
            | "is"
            | "it"
            | "ka"
            | "kk"
            | "lt"
            | "lv"
            | "mk"
            | "nb"
            | "nl"
            | "nn"
            | "no"
            | "pl"
            | "pt"
            | "ro"
            | "ru"
            | "sk"
            | "sl"
            | "sq"
            | "sr"
            | "sv"
            | "tr"
            | "uk"
            | "vi"
    ) {
        ','
    } else {
        '.'
    }
}

#[macro_export]
macro_rules! tr {
    ($en:literal) => {
        $crate::tr($en)
    };
    ($en:literal, $($name:ident = $value:expr),+ $(,)?) => {
        $crate::fill(
            $crate::tr($en),
            &[$((stringify!($name), ($value).to_string())),+],
        )
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                rust_sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }

    fn tr_texts(src: &str) -> Vec<String> {
        tr_literals(src)
    }

    /// Every `tr!("…")` text in the workspace sources needs a German translation.
    #[test]
    fn all_ui_texts_are_translated() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = Vec::new();
        rust_sources(&root.join("crates"), &mut files);
        rust_sources(&root.join("apps"), &mut files);
        files.retain(|f| !f.starts_with(root.join("crates/i18n")));
        assert!(files.len() > 10, "workspace sources not found");
        let mut missing = Vec::new();
        for file in files {
            let src = std::fs::read_to_string(&file).unwrap_or_default();
            for text in tr_texts(&src) {
                if !german().contains_key(text.as_str()) {
                    missing.push(text);
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "missing German translations: {missing:#?}"
        );
    }

    /// The text of every `T("…")` / `Tf("…", …)` in C++ source `src` (adjacent string literals
    /// joined, escapes `\\n`, `\\"` and `\\\\` resolved).
    fn cpp_t_literals(src: &str) -> Vec<String> {
        let mut texts = Vec::new();
        let bytes = src.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if !src.is_char_boundary(i) {
                i += 1;
                continue;
            }
            let at_call = (src[i..].starts_with("T(\"") || src[i..].starts_with("Tf(\""))
                && (i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_'));
            if !at_call {
                i += 1;
                continue;
            }
            i += src[i..].find('"').unwrap_or(0);
            let mut text = String::new();
            // One or more adjacent literals: "a" "b".
            while i < bytes.len() && bytes[i] == b'"' {
                i += 1;
                while i < bytes.len() && bytes[i] != b'"' {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        match bytes[i + 1] {
                            b'n' => text.push('\n'),
                            other => text.push(char::from(other)),
                        }
                        i += 2;
                        continue;
                    }
                    let ch = src[i..].chars().next().unwrap_or(' ');
                    text.push(ch);
                    i += ch.len_utf8();
                }
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_whitespace() {
                    i += 1;
                }
            }
            texts.push(text);
        }
        texts
    }

    #[test]
    fn cpp_literals_are_found() {
        let src = "x = T(\"Undo\"); y = Tf(\"Sheet {page}\", {}); z = T(\"a \"\n   \"b\\n\");";
        assert_eq!(cpp_t_literals(src), vec!["Undo", "Sheet {page}", "a b\n"]);
        assert!(cpp_t_literals("QStringLiteral(\"x\"); FT(\"y\")").is_empty());
    }

    /// Every `T("…")` text of the KDE shell (`apps/lumaprint-kde/src`) needs a German translation.
    #[test]
    fn all_kde_shell_texts_are_translated() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../apps/lumaprint-kde/src");
        let Ok(entries) = std::fs::read_dir(&dir) else {
            return;
        };
        let mut missing = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.extension().is_some_and(|e| e == "cpp" || e == "h") {
                continue;
            }
            let src = std::fs::read_to_string(&path).unwrap_or_default();
            for text in cpp_t_literals(&src) {
                if !german().contains_key(text.as_str()) {
                    missing.push(format!("{}: {text:?}", path.display()));
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "missing German translations: {missing:#?}"
        );
    }

    /// A translation must use exactly the placeholders of the English text.
    #[test]
    fn translations_keep_placeholders() {
        fn names(text: &str) -> Vec<&str> {
            let mut out: Vec<&str> = text
                .split('{')
                .skip(1)
                .filter_map(|part| part.split_once('}').map(|(name, _)| name))
                .collect();
            out.sort_unstable();
            out
        }
        for (en, de) in de::TABLES.iter().flat_map(|t| t.iter()) {
            assert_eq!(names(en), names(de), "{en:?} -> {de:?}");
        }
    }

    /// The same English text must not be translated differently in two places.
    #[test]
    fn translations_are_unambiguous() {
        let mut seen: HashMap<&str, &str> = HashMap::new();
        for (en, de) in de::TABLES.iter().flat_map(|t| t.iter()) {
            if let Some(previous) = seen.insert(en, de) {
                assert_eq!(previous, *de, "{en:?} translated twice");
            }
        }
    }

    #[test]
    fn placeholders_are_filled() {
        assert_eq!(
            fill(
                "Sheet {page} of {total}",
                &[("page", "2".into()), ("total", "5".into())]
            ),
            "Sheet 2 of 5"
        );
    }

    #[test]
    fn line_continuations_are_joined() {
        assert_eq!(tr_texts("tr!(\"a \\\n      b\")"), vec!["a b".to_string()]);
    }

    #[test]
    fn text_on_the_next_line_is_found() {
        assert_eq!(
            tr_texts("tr!(\n    \"a {n}\",\n    n = 1\n)"),
            vec!["a {n}".to_string()]
        );
    }

    #[test]
    fn decimal_separator_respects_locale_conventions() {
        assert_eq!(decimal_separator_from_locale("en_US.UTF-8"), '.');
        assert_eq!(decimal_separator_from_locale("en_GB.UTF-8"), '.');
        assert_eq!(decimal_separator_from_locale("C"), '.');
        assert_eq!(decimal_separator_from_locale("POSIX"), '.');
        assert_eq!(decimal_separator_from_locale("de_CH.UTF-8"), '.');
        assert_eq!(decimal_separator_from_locale("es_MX.UTF-8"), '.');
        assert_eq!(decimal_separator_from_locale("ja_JP.UTF-8"), '.');

        assert_eq!(decimal_separator_from_locale("de_DE.UTF-8"), ',');
        assert_eq!(decimal_separator_from_locale("de_AT.UTF-8"), ',');
        assert_eq!(decimal_separator_from_locale("fr_FR.UTF-8"), ',');
        assert_eq!(decimal_separator_from_locale("en_DE.UTF-8"), ',');
        assert_eq!(decimal_separator_from_locale("en_DK.UTF-8"), ',');
        assert_eq!(decimal_separator_from_locale("nl_NL@euro"), ',');
    }
}
