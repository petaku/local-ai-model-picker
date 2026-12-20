//! Model catalog. The default list is `data/catalog.json`, embedded in the exe.
//! A custom file (same format) replaces it when present, so the list can be updated without rebuilding:
//!   1. `MODEL_PICKER_CATALOG=<path>` (for testing), else
//!   2. `%APPDATA%\LocalAiModelPicker\catalog.json`.
//! An invalid custom file is ignored (the embedded list is used) and the reason is reported to the UI.

use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Task {
    General,
    Coding,
    Reasoning,
    Vision,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Model {
    pub name: String,
    /// Ollama tag (default quantization is ~Q4_K_M).
    pub ollama: String,
    /// Total parameters, in billions.
    pub params_b: f64,
    /// Parameters active per token (differs from total for MoE models).
    pub active_b: f64,
    pub task: Task,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Quant {
    pub name: String,
    /// GB of weights per billion parameters.
    pub gb_per_b: f64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Catalog {
    #[serde(default)]
    pub updated: String,
    pub quants: Vec<Quant>,
    pub models: Vec<Model>,
}

pub struct Loaded {
    pub catalog: Catalog,
    /// Why a custom file was ignored, if it was.
    pub error: Option<String>,
    /// Local date/time of the last successful download ("YYYY-MM-DD HH:MM"), if the list came from one.
    pub fetched: Option<String>,
}

/// Where the "Update model list" button downloads from. Override with `MODEL_PICKER_CATALOG_URL` (testing).
pub const DEFAULT_URL: &str =
    "https://raw.githubusercontent.com/petaku/local-ai-model-picker/main/data/catalog.json";
const MAX_DOWNLOAD_BYTES: u64 = 1 << 20;

const EMBEDDED: &str = include_str!("../data/catalog.json");

impl Catalog {
    pub fn parse(text: &str) -> Result<Catalog, String> {
        let mut c: Catalog = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| e.to_string())?;
        c.validate()?;
        Ok(c)
    }

    fn validate(&mut self) -> Result<(), String> {
        if self.models.is_empty() {
            return Err("no models".into());
        }
        if self.quants.is_empty() {
            return Err("no quants".into());
        }
        for q in &self.quants {
            if q.name.trim().is_empty() || !(q.gb_per_b.is_finite() && q.gb_per_b > 0.0) {
                return Err(format!("bad quant '{}'", q.name));
            }
        }
        for m in &self.models {
            if m.name.trim().is_empty() || m.ollama.trim().is_empty() {
                return Err("a model has an empty name or ollama tag".into());
            }
            let ok = |v: f64| v.is_finite() && v > 0.0;
            if !ok(m.params_b) || !ok(m.active_b) || m.active_b > m.params_b {
                return Err(format!("'{}': params_b/active_b must be > 0 and active_b <= params_b", m.name));
            }
        }
        // Best quality (largest) first; the fit logic relies on this order.
        self.quants.sort_by(|a, b| b.gb_per_b.partial_cmp(&a.gb_per_b).unwrap());
        Ok(())
    }

    pub fn embedded() -> Catalog {
        Catalog::parse(EMBEDDED).expect("embedded data/catalog.json is invalid")
    }
}

fn cache_path() -> Option<PathBuf> {
    Some(crate::i18n::app_dir()?.join("catalog.json"))
}

fn meta_path() -> Option<PathBuf> {
    Some(crate::i18n::app_dir()?.join("catalog.meta"))
}

fn read_fetched() -> Option<String> {
    let t = std::fs::read_to_string(meta_path()?).ok()?;
    let v = t.lines().find_map(|l| l.strip_prefix("fetched="))?.trim().to_string();
    (!v.is_empty()).then_some(v)
}

fn embedded_loaded(error: Option<String>) -> Loaded {
    Loaded { catalog: Catalog::embedded(), error, fetched: None }
}

fn read_catalog(path: &PathBuf) -> Result<Catalog, String> {
    std::fs::read_to_string(path).map_err(|e| e.to_string()).and_then(|t| Catalog::parse(&t))
}

/// Order of precedence:
/// 1. `MODEL_PICKER_CATALOG=<path>` (testing), always wins.
/// 2. `%APPDATA%\LocalAiModelPicker\catalog.json` (downloaded by the Update button, or placed by the user).
///    A *downloaded* copy older than the embedded list (e.g. after upgrading the app) is ignored.
/// 3. The list embedded in the exe.
pub fn load() -> Loaded {
    if let Some(p) = std::env::var_os("MODEL_PICKER_CATALOG") {
        let path = PathBuf::from(p);
        return match read_catalog(&path) {
            Ok(catalog) => Loaded { catalog, error: None, fetched: None },
            Err(e) => embedded_loaded(Some(e)),
        };
    }
    let Some(path) = cache_path().filter(|p| p.is_file()) else {
        return embedded_loaded(None);
    };
    match read_catalog(&path) {
        Ok(catalog) => {
            let fetched = read_fetched();
            if fetched.is_some() && catalog.updated < Catalog::embedded().updated {
                return embedded_loaded(None);
            }
            Loaded { catalog, error: None, fetched }
        }
        Err(e) => embedded_loaded(Some(e)),
    }
}

/// Download and validate a catalog. Blocking: call it from a worker thread.
pub fn fetch() -> Result<(String, Catalog), String> {
    use std::io::Read;
    let url = std::env::var("MODEL_PICKER_CATALOG_URL").unwrap_or_else(|_| DEFAULT_URL.to_string());
    let resp = ureq::get(&url)
        .timeout(std::time::Duration::from_secs(15))
        .call()
        .map_err(|e| e.to_string())?;
    let mut text = String::new();
    resp.into_reader().take(MAX_DOWNLOAD_BYTES).read_to_string(&mut text).map_err(|e| e.to_string())?;
    let catalog = Catalog::parse(&text)?;
    Ok((text, catalog))
}

/// Store a downloaded catalog (exactly as received) and the time it was fetched.
pub fn save_fetched(text: &str, fetched: &str) -> Result<(), String> {
    let dir = crate::i18n::app_dir().ok_or("no %APPDATA%")?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("catalog.json"), text).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("catalog.meta"), format!("fetched={fetched}\n")).map_err(|e| e.to_string())
}

/// Local time as "YYYY-MM-DD HH:MM".
#[cfg(windows)]
pub fn now_string() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute)
}

#[cfg(not(windows))]
pub fn now_string() -> String {
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_catalog_is_valid() {
        let c = Catalog::embedded();
        assert_eq!(c.models.len(), 27);
        // quants sorted best quality first
        assert!(c.quants.windows(2).all(|w| w[0].gb_per_b >= w[1].gb_per_b));
    }

    #[test]
    fn rejects_bad_data() {
        let base = r#"{"quants":[{"name":"Q4","gb_per_b":0.6}],"models":[MODEL]}"#;
        let good = r#"{"name":"A","ollama":"a:1b","params_b":1.0,"active_b":1.0,"task":"general"}"#;
        assert!(Catalog::parse(&base.replace("MODEL", good)).is_ok());

        for bad in [
            r#"{"name":"A","ollama":"a:1b","params_b":0,"active_b":0,"task":"general"}"#,
            r#"{"name":"A","ollama":"a:1b","params_b":1.0,"active_b":2.0,"task":"general"}"#,
            r#"{"name":"","ollama":"a:1b","params_b":1.0,"active_b":1.0,"task":"general"}"#,
            r#"{"name":"A","ollama":"a:1b","params_b":1.0,"active_b":1.0,"task":"nonsense"}"#,
        ] {
            assert!(Catalog::parse(&base.replace("MODEL", bad)).is_err(), "accepted: {bad}");
        }
        assert!(Catalog::parse(r#"{"quants":[],"models":[]}"#).is_err());
        assert!(Catalog::parse("not json").is_err());
    }

    #[test]
    fn accepts_utf8_bom() {
        let text = format!("\u{feff}{}", EMBEDDED);
        assert!(Catalog::parse(&text).is_ok());
    }
}
