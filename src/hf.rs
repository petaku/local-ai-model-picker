//! Search Hugging Face for GGUF models and read the real file size of every quantization.
//! Blocking (`ureq`): call from a worker thread.

use crate::catalog::Task;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::collections::HashMap;

const DEFAULT_BASE: &str = "https://huggingface.co";
const MAX_REPOS: usize = 12;

#[derive(Clone, Debug, PartialEq)]
pub struct Quant {
    pub name: String,
    pub size_gb: f64,
}

#[derive(Clone, Debug)]
pub struct Repo {
    pub id: String,
    pub params_b: f64,
    pub downloads: u64,
    pub task: Task,
    /// Largest (best quality) first.
    pub quants: Vec<Quant>,
}

#[derive(Deserialize)]
struct SearchItem {
    id: String,
}

#[derive(Deserialize)]
struct Detail {
    id: String,
    #[serde(default)]
    private: bool,
    #[serde(default)]
    gated: serde_json::Value,
    #[serde(default)]
    downloads: u64,
    #[serde(default)]
    pipeline_tag: Option<String>,
    #[serde(default)]
    tags: Vec<String>,
    gguf: Option<Gguf>,
    #[serde(default)]
    siblings: Vec<Sibling>,
}

#[derive(Deserialize)]
struct Gguf {
    total: Option<u64>,
}

#[derive(Deserialize)]
struct Sibling {
    rfilename: String,
    size: Option<u64>,
}

fn base_url() -> String {
    std::env::var("MODEL_PICKER_HF_URL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| DEFAULT_BASE.to_string())
}

fn get_json<T: DeserializeOwned>(url: &str, query: &[(&str, &str)]) -> Result<T, String> {
    let text = crate::net::get_text(url, query)?;
    serde_json::from_str(&text).map_err(|e| format!("unexpected response: {e}"))
}

/// Repo ids come from the server and go into a URL path: accept only the characters Hugging Face allows.
fn safe_repo_id(id: &str) -> bool {
    id.split('/').count() == 2
        && id.split('/').all(|p| !p.is_empty() && !p.starts_with('.') && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')))
}

/// "Qwen3-4B-Q4_K_M.gguf" -> "Q4_K_M"; "Qwen3-4B-UD-Q4_K_XL.gguf" -> "UD-Q4_K_XL"; "Q4_K_M/m-00001-of-00002.gguf" -> "Q4_K_M".
/// Full-precision files (F16, BF16, F32) and anything without a quant label give `None`.
fn quant_of(path: &str) -> Option<String> {
    let stem = path.strip_suffix(".gguf").unwrap_or(path);
    let toks: Vec<&str> = stem.split(['-', '.', '/']).collect();
    for (i, t) in toks.iter().enumerate() {
        let u = t.to_ascii_uppercase();
        let rest = u.strip_prefix("IQ").or_else(|| u.strip_prefix('Q'));
        let looks_like_quant = rest.is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
            && u.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if looks_like_quant {
            let ud = i > 0 && toks[i - 1].eq_ignore_ascii_case("UD");
            return Some(if ud { format!("UD-{u}") } else { u });
        }
    }
    None
}

/// GGUF files that are not the model itself: vision projector, multi-token-prediction / draft heads, imatrix data.
fn is_auxiliary(lower_basename: &str) -> bool {
    ["mmproj", "mtp", "imatrix", "draft"].iter().any(|p| lower_basename.starts_with(p))
        || lower_basename.contains("-draft")
        || lower_basename.contains("-mmproj")
}

pub fn guess_task(id: &str, pipeline: Option<&str>, tags: &[String]) -> Task {
    let name = id.to_ascii_lowercase();
    let has = |t: &str| tags.iter().any(|x| x.eq_ignore_ascii_case(t));
    if name.contains("coder") || name.contains("code") {
        Task::Coding
    } else if pipeline == Some("image-text-to-text") || has("vision") || has("multimodal") || name.contains("-vl") {
        Task::Vision
    } else if name.contains("reason") || name.contains("think") || name.contains("-r1") {
        Task::Reasoning
    } else {
        Task::General
    }
}

/// Turn a repo's API answer into a `Repo`; `None` when it cannot be used (gated/private, no size info, no quants).
fn to_repo(d: Detail) -> Option<Repo> {
    let gated = !matches!(d.gated, serde_json::Value::Null | serde_json::Value::Bool(false));
    if d.private || gated {
        return None;
    }
    let params_b = d.gguf.and_then(|g| g.total)? as f64 / 1e9;
    if !(params_b.is_finite() && params_b > 0.0) {
        return None;
    }
    // Several shards of one quant (…-00001-of-00003.gguf) add up to one model.
    let mut sizes: HashMap<String, u64> = HashMap::new();
    for s in &d.siblings {
        let lower = s.rfilename.to_ascii_lowercase();
        let base = lower.rsplit('/').next().unwrap_or(&lower);
        if !lower.ends_with(".gguf") || is_auxiliary(base) {
            continue;
        }
        if let (Some(q), Some(size)) = (quant_of(&s.rfilename), s.size) {
            *sizes.entry(q).or_default() += size;
        }
    }
    let mut quants: Vec<Quant> =
        sizes.into_iter().map(|(name, b)| Quant { name, size_gb: b as f64 / 1e9 }).filter(|q| q.size_gb > 0.0).collect();
    if quants.is_empty() {
        return None;
    }
    quants.sort_by(|a, b| b.size_gb.partial_cmp(&a.size_gb).unwrap().then_with(|| a.name.cmp(&b.name)));
    let task = guess_task(&d.id, d.pipeline_tag.as_deref(), &d.tags);
    Some(Repo { id: d.id, params_b, downloads: d.downloads, task, quants })
}

fn repo_detail(base: &str, id: &str) -> Result<Option<Repo>, String> {
    let d: Detail = get_json(&format!("{base}/api/models/{id}"), &[("blobs", "true")])?;
    Ok(to_repo(d))
}

/// Most downloaded GGUF repos matching `query`, with their quantizations. Repos that cannot be used are left out.
pub fn search(query: &str) -> Result<Vec<Repo>, String> {
    let base = base_url();
    let items: Vec<SearchItem> = get_json(
        &format!("{base}/api/models"),
        &[("search", query), ("filter", "gguf"), ("sort", "downloads"), ("direction", "-1"), ("limit", &MAX_REPOS.to_string())],
    )?;
    let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).filter(|i| safe_repo_id(i)).collect();

    let results: Vec<Result<Option<Repo>, String>> = std::thread::scope(|s| {
        let handles: Vec<_> = ids.iter().map(|id| s.spawn(|| repo_detail(&base, id))).collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("worker failed".into()))).collect()
    });

    let mut repos = Vec::new();
    let mut first_err = None;
    for r in results {
        match r {
            Ok(Some(repo)) => repos.push(repo),
            Ok(None) => {}
            Err(e) => first_err = first_err.or(Some(e)),
        }
    }
    match (repos.is_empty(), first_err) {
        (true, Some(e)) => Err(e),
        _ => Ok(repos),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quant_names() {
        assert_eq!(quant_of("Qwen3-4B-Q4_K_M.gguf").as_deref(), Some("Q4_K_M"));
        assert_eq!(quant_of("Qwen3-4B-UD-Q4_K_XL.gguf").as_deref(), Some("UD-Q4_K_XL"));
        assert_eq!(quant_of("Qwen3-4B-IQ4_XS.gguf").as_deref(), Some("IQ4_XS"));
        assert_eq!(quant_of("model.q8_0.gguf").as_deref(), Some("Q8_0"));
        assert_eq!(quant_of("Q4_K_M/model-00001-of-00002.gguf").as_deref(), Some("Q4_K_M"));
        assert_eq!(quant_of("Qwen3-4B-BF16.gguf"), None);
        assert_eq!(quant_of("Qwen3-4B-f16.gguf"), None);
    }

    #[test]
    fn repo_ids() {
        assert!(safe_repo_id("unsloth/Qwen3-4B-GGUF"));
        assert!(!safe_repo_id("a/b/c"));
        assert!(!safe_repo_id("../x"));
        assert!(!safe_repo_id("a/b?x=1"));
    }

    fn detail(json: &str) -> Detail {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn shards_add_up_and_extras_are_ignored() {
        let r = to_repo(detail(
            r#"{"id":"o/M-GGUF","gated":false,"downloads":5,"gguf":{"total":8000000000},"siblings":[
            {"rfilename":"M-Q4_K_M-00001-of-00002.gguf","size":3000000000},
            {"rfilename":"M-Q4_K_M-00002-of-00002.gguf","size":2000000000},
            {"rfilename":"M-Q2_K.gguf","size":2500000000},
            {"rfilename":"mmproj-M-Q8_0.gguf","size":900000000},
            {"rfilename":"mtp-M-Q4_K_M.gguf","size":400000000},
            {"rfilename":"M-BF16.gguf","size":16000000000},
            {"rfilename":"README.md","size":10}]}"#,
        ))
        .unwrap();
        assert_eq!(r.quants, vec![Quant { name: "Q4_K_M".into(), size_gb: 5.0 }, Quant { name: "Q2_K".into(), size_gb: 2.5 }]);
        assert!((r.params_b - 8.0).abs() < 1e-9);
    }

    #[test]
    fn gated_or_unsized_repos_are_dropped() {
        let sib = r#""siblings":[{"rfilename":"M-Q4_K_M.gguf","size":1000}]"#;
        assert!(to_repo(detail(&format!(r#"{{"id":"o/m","gated":"auto","gguf":{{"total":1000000000}},{sib}}}"#))).is_none());
        assert!(to_repo(detail(&format!(r#"{{"id":"o/m","gated":false,{sib}}}"#))).is_none());
        assert!(to_repo(detail(r#"{"id":"o/m","gated":false,"gguf":{"total":1000000000},"siblings":[]}"#)).is_none());
    }
}
