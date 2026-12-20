//! UI translations. Texts live in `lang/<code>.txt` (key=value per line, UTF-8, embedded at build time).
//! English fills any key a language lacks. All files must have the same key set (checked by a test).

use std::collections::HashMap;

pub struct Lang {
    pub code: &'static str,
    /// Native name shown in the language menu.
    pub native: &'static str,
    pub rtl: bool,
    text: &'static str,
}

macro_rules! lang {
    ($code:literal, $native:literal, $rtl:literal) => {
        Lang {
            code: $code,
            native: $native,
            rtl: $rtl,
            text: include_str!(concat!("../lang/", $code, ".txt")),
        }
    };
}

/// Order = order of the language menu (same set as the Android and FineVolume apps).
pub static LANGS: &[Lang] = &[
    lang!("ar", "العربية", true),
    lang!("my", "မြန်မာ", false),
    lang!("zh", "中文", false),
    lang!("de", "Deutsch", false),
    lang!("en", "English", false),
    lang!("fr", "Français", false),
    lang!("hi", "हिन्दी", false),
    lang!("ja", "日本語", false),
    lang!("km", "ខ្មែរ", false),
    lang!("ko", "한국어", false),
    lang!("lo", "ລາວ", false),
    lang!("pt", "Português", false),
    lang!("es", "Español", false),
    lang!("th", "ไทย", false),
];

pub const FALLBACK: &str = "en";

/// UI font override per language. Without it the text engine may fall back to a font that
/// lacks glyphs (e.g. a Traditional-Chinese font for Simplified Chinese text).
pub fn font_for(code: &str) -> &'static str {
    match code {
        "zh" => "Microsoft YaHei UI",
        "ja" => "Yu Gothic UI",
        "ko" => "Malgun Gothic",
        _ => "",
    }
}

pub fn index_of(code: &str) -> Option<usize> {
    LANGS.iter().position(|l| l.code == code)
}

fn parse(text: &str) -> HashMap<&str, &str> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim_end_matches('\r');
            if l.is_empty() || l.starts_with('#') {
                return None;
            }
            l.split_once('=')
        })
        .collect()
}

pub struct Strings {
    map: HashMap<&'static str, String>,
}

impl Strings {
    pub fn load(code: &str) -> Self {
        let en = parse(LANGS[index_of(FALLBACK).unwrap()].text);
        let mut map: HashMap<&'static str, String> =
            en.iter().map(|(k, v)| (*k, (*v).to_string())).collect();
        if let Some(i) = index_of(code) {
            for (k, v) in parse(LANGS[i].text) {
                if let Some(slot) = map.get_mut(k) {
                    *slot = v.to_string();
                }
            }
        }
        Strings { map }
    }

    pub fn get(&self, key: &str) -> &str {
        self.map.get(key).map(String::as_str).unwrap_or("")
    }

    /// Replace `{name}` placeholders.
    pub fn fmt(&self, key: &str, args: &[(&str, String)]) -> String {
        let mut s = self.get(key).to_string();
        for (k, v) in args {
            s = s.replace(&format!("{{{k}}}"), v);
        }
        s
    }
}

/// Windows UI language -> supported code (primary language id), else English.
#[cfg(windows)]
pub fn system_language() -> &'static str {
    use windows::Win32::Globalization::GetUserDefaultUILanguage;
    let id = unsafe { GetUserDefaultUILanguage() } & 0x3ff;
    match id {
        0x01 => "ar",
        0x55 => "my",
        0x04 => "zh",
        0x07 => "de",
        0x0c => "fr",
        0x39 => "hi",
        0x11 => "ja",
        0x53 => "km",
        0x12 => "ko",
        0x54 => "lo",
        0x16 => "pt",
        0x0a => "es",
        0x1e => "th",
        _ => FALLBACK,
    }
}

#[cfg(not(windows))]
pub fn system_language() -> &'static str {
    FALLBACK
}

/// Per-user data folder: `%APPDATA%\LocalAiModelPicker` (settings.txt, catalog.json, catalog.meta).
pub fn app_dir() -> Option<std::path::PathBuf> {
    let base = std::env::var_os("APPDATA")?;
    Some(std::path::PathBuf::from(base).join("LocalAiModelPicker"))
}

fn settings_path() -> Option<std::path::PathBuf> {
    Some(app_dir()?.join("settings.txt"))
}

pub fn saved_language() -> Option<&'static str> {
    let text = std::fs::read_to_string(settings_path()?).ok()?;
    let code = text.lines().find_map(|l| l.strip_prefix("language="))?.trim();
    index_of(code).map(|i| LANGS[i].code)
}

pub fn save_language(code: &str) {
    if let Some(p) = settings_path() {
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(p, format!("language={code}\n"));
    }
}

/// Saved choice, else Windows UI language if supported, else English.
/// `MODEL_PICKER_LANG=<code>` overrides everything (for testing; never saved).
pub fn initial_language() -> &'static str {
    if let Ok(c) = std::env::var("MODEL_PICKER_LANG") {
        if let Some(i) = index_of(c.trim()) {
            return LANGS[i].code;
        }
    }
    saved_language().unwrap_or_else(system_language)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn keys(text: &str) -> BTreeSet<&str> {
        parse(text).keys().copied().collect()
    }

    #[test]
    fn fourteen_languages() {
        assert_eq!(LANGS.len(), 14);
    }

    #[test]
    fn every_language_has_the_english_key_set() {
        let en = keys(LANGS[index_of("en").unwrap()].text);
        for l in LANGS {
            assert_eq!(keys(l.text), en, "key set of {} differs from en", l.code);
        }
    }

    #[test]
    fn placeholders_match_english() {
        let en = parse(LANGS[index_of("en").unwrap()].text);
        for l in LANGS {
            for (k, v) in parse(l.text) {
                let ph = |s: &str| {
                    let mut p: Vec<String> = s
                        .split('{')
                        .skip(1)
                        .filter_map(|x| x.split_once('}').map(|(n, _)| n.to_string()))
                        .collect();
                    p.sort();
                    p
                };
                assert_eq!(ph(v), ph(en[k]), "placeholders of '{k}' in {}", l.code);
            }
        }
    }

    #[test]
    fn no_empty_values() {
        for l in LANGS {
            for (k, v) in parse(l.text) {
                assert!(!v.trim().is_empty(), "empty '{k}' in {}", l.code);
            }
        }
    }
}
