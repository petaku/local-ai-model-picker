//! Search the Ollama library (ollama.com/library).
//!
//! Ollama has no public search API, so this reads its web pages (`/search?q=…` and `/library/<name>/tags`). That is fragile:
//! if the site changes its markup the parsers below return nothing and the tests (which use real markup) are the place to fix it.
//! Blocking: call from a worker thread.

use crate::catalog::Task;
use crate::net::get_text;

const DEFAULT_BASE: &str = "https://ollama.com";
const MAX_MODELS: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    /// What follows the colon in `ollama run <name>:<tag>`.
    pub tag: String,
    pub params_b: f64,
    /// Active parameters for Mixture-of-Experts tags such as `30b-a3b`; equals `params_b` otherwise.
    pub active_b: f64,
    pub size_gb: f64,
    /// Only size tokens (`4b`, `30b-a3b`): Ollama's default build of that size, as opposed to `-instruct-q8_0`, `-mtp-…` and similar variants.
    pub plain: bool,
    /// Quantization named in the tag (`Q8_0`, `FP16`), if any; plain tags are Ollama's default, usually ~Q4.
    pub quant: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub downloads: u64,
    pub task: Task,
    pub tags: Vec<Tag>,
}

struct Hit {
    name: String,
    downloads: u64,
    capabilities: Vec<String>,
}

fn base_url() -> String {
    std::env::var("MODEL_PICKER_OLLAMA_URL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| DEFAULT_BASE.to_string())
}

/// Library names end up in a URL path: letters, digits, `-`, `_`, `.` only.
fn safe_name(n: &str) -> bool {
    !n.is_empty() && !n.starts_with('.') && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Result list of `/search?q=…`: each model is an `<li>` with `href="/library/<name>"`, a `title="N downloads"` and capability badges.
fn parse_search(html: &str) -> Vec<Hit> {
    let mut out = Vec::new();
    for seg in html.split("<li ").skip(1) {
        let seg = seg.split("</li>").next().unwrap_or(seg);
        let Some(start) = seg.find("href=\"/library/") else { continue };
        let rest = &seg[start + "href=\"/library/".len()..];
        let name = rest.split('"').next().unwrap_or("");
        if !safe_name(name) {
            continue; // also skips community models (/user/name) and tag links (name:tag)
        }
        let downloads = seg
            .find(" downloads\"")
            .and_then(|end| {
                let b = seg[..end].rfind("title=\"")?;
                seg[b + "title=\"".len()..end].replace(',', "").trim().parse::<u64>().ok()
            })
            .unwrap_or(0);
        let capabilities: Vec<String> = ["vision", "thinking", "tools", "embedding", "cloud"]
            .iter()
            .filter(|c| seg.contains(&format!(">{c}</span>")))
            .map(|c| c.to_string())
            .collect();
        out.push(Hit { name: name.to_string(), downloads, capabilities });
    }
    out
}

/// "2.5GB" -> 2.5, "523MB" -> 0.523. Anything else (e.g. "-" for cloud tags) -> `None`.
fn parse_size_gb(s: &str) -> Option<f64> {
    let s = s.trim();
    let (num, mult) = if let Some(n) = s.strip_suffix("GB") {
        (n, 1.0)
    } else if let Some(n) = s.strip_suffix("MB") {
        (n, 0.001)
    } else if let Some(n) = s.strip_suffix("TB") {
        (n, 1000.0)
    } else {
        return None;
    };
    num.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0).map(|v| v * mult)
}

/// "4b" -> 4.0, "0.6b" -> 0.6, "270m" -> 0.27, "e2b" -> 2.0
fn parse_param_token(tok: &str) -> Option<f64> {
    let t = tok.to_ascii_lowercase();
    let t = t.strip_prefix('e').unwrap_or(&t);
    let (num, div) = if let Some(n) = t.strip_suffix('b') {
        (n, 1.0)
    } else if let Some(n) = t.strip_suffix('m') {
        (n, 1000.0)
    } else {
        return None;
    };
    if !num.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    num.parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0).map(|v| v / div)
}

/// "30b-a3b-instruct-q4_K_M" -> (30.0, 3.0). Tags without a size (`latest`, `cloud` tags) give `None`.
fn params_of(tag: &str) -> Option<(f64, f64)> {
    let toks: Vec<&str> = tag.split('-').collect();
    if toks.iter().any(|t| t.eq_ignore_ascii_case("cloud")) {
        return None;
    }
    let total = toks.iter().find_map(|t| parse_param_token(t))?;
    let active = toks
        .iter()
        .find_map(|t| {
            let lower = t.to_ascii_lowercase();
            let rest = lower.strip_prefix('a')?;
            if rest.ends_with('b') { parse_param_token(rest) } else { None }
        })
        .filter(|a| *a <= total)
        .unwrap_or(total);
    Some((total, active))
}

fn is_active_token(t: &str) -> bool {
    let l = t.to_ascii_lowercase();
    l.strip_prefix('a').is_some_and(|r| r.ends_with('b') && parse_param_token(r).is_some())
}

fn is_plain(tag: &str) -> bool {
    tag.split('-').all(|t| parse_param_token(t).is_some() || is_active_token(t))
}

/// "…-q8_0" -> "Q8_0", "…-fp16" -> "FP16", "…-nvfp4" -> "NVFP4".
fn quant_in(tag: &str) -> Option<String> {
    tag.split('-').find_map(|t| {
        let l = t.to_ascii_lowercase();
        let digits_after = |p: &str| l.strip_prefix(p).is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()));
        ["q", "fp", "bf", "nvfp", "mxfp", "int"].iter().any(|p| digits_after(p)).then(|| t.to_ascii_uppercase())
    })
}

/// `/library/<name>/tags`: every tag has a hidden `<input class="command hidden" value="<name>:<tag>" />`
/// followed by a cell with its file size.
fn parse_tags(html: &str, name: &str) -> Vec<Tag> {
    let marker = format!("<input class=\"command hidden\" value=\"{name}:");
    let mut out: Vec<Tag> = Vec::new();
    for seg in html.split(&marker).skip(1) {
        let tag = seg.split('"').next().unwrap_or("");
        let window = &seg[..seg.len().min(3000)];
        const CELL: &str = "text-[13px]\">";
        let size = window.find(CELL).and_then(|i| window[i + CELL.len()..].split('<').next()).and_then(parse_size_gb);
        if let (Some((params_b, active_b)), Some(size_gb)) = (params_of(tag), size) {
            if !out.iter().any(|t| t.tag == tag) {
                out.push(Tag { tag: tag.to_string(), params_b, active_b, size_gb, plain: is_plain(tag), quant: quant_in(tag) });
            }
        }
    }
    out
}

/// Most relevant library models for `query` (up to 8) with every sized tag. Embedding and cloud-only models are left out.
pub fn search(query: &str) -> Result<Vec<Entry>, String> {
    let base = base_url();
    let html = get_text(&format!("{base}/search"), &[("q", query)])?;
    let hits: Vec<Hit> = parse_search(&html)
        .into_iter()
        .filter(|h| !h.capabilities.iter().any(|c| c == "embedding"))
        .take(MAX_MODELS)
        .collect();

    let pages: Vec<Result<String, String>> = std::thread::scope(|s| {
        let handles: Vec<_> = hits.iter().map(|h| s.spawn(|| get_text(&format!("{base}/library/{}/tags", h.name), &[]))).collect();
        handles.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("worker failed".into()))).collect()
    });

    let mut entries = Vec::new();
    let mut first_err = None;
    for (hit, page) in hits.into_iter().zip(pages) {
        match page {
            Ok(html) => {
                let tags = parse_tags(&html, &hit.name);
                if !tags.is_empty() {
                    let task = crate::hf::guess_task(&hit.name, None, &hit.capabilities);
                    entries.push(Entry { name: hit.name, downloads: hit.downloads, task, tags });
                }
            }
            Err(e) => first_err = first_err.or(Some(e)),
        }
    }
    match (entries.is_empty(), first_err) {
        (true, Some(e)) => Err(e),
        _ => Ok(entries),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Trimmed copies of the real markup (checked against ollama.com on 2026-12-20).
    const SEARCH: &str = r#"
<li  class="border-t-[0.5px] border-line first:border-t-0">
  <a href="/library/qwen3" class="group grid">
    <h2 title="qwen3"><span >qwen3</span></h2>
    <div><span  class="x">tools</span><span  class="x">thinking</span></div>
    <span class="x" title="48,358,195 downloads"><svg></svg><span >48.4M</span></span>
    <span class="x"><span >58 tags</span></span>
  </a>
</li>
<li  class="border-t-[0.5px]">
  <a href="/library/nomic-embed-text" class="group grid">
    <span  class="x">embedding</span>
    <span title="1,000 downloads"></span>
  </a>
</li>
<li><a href="/someuser/community-model">x</a></li>
<li><a href="/library/qwen3:4b">x</a></li>
"#;

    const TAGS: &str = r#"
<div class="hidden md:flex flex-col space-y-[6px]">
  <div class="grid grid-cols-12 items-center">
    <span class="flex items-center font-medium col-span-6 group text-sm">
      <a href="/library/qwen3:latest" class="group-hover:underline">qwen3:latest</a>
      <input class="command hidden" value="qwen3:latest" />
    </span>
    <p  class="col-span-2 text-neutral-500 text-[13px]">5.2GB</p>
    <p class="col-span-2 text-neutral-500 text-[13px]">40K</p>
  </div>
</div>
<div>
      <input class="command hidden" value="qwen3:4b" />
    </span>
    <p  class="col-span-2 text-neutral-500 text-[13px]">2.5GB</p>
    <p class="col-span-2 text-neutral-500 text-[13px]">256K</p>
</div>
<div>
      <input class="command hidden" value="qwen3:0.6b" />
    <p  class="col-span-2 text-neutral-500 text-[13px]">523MB</p>
</div>
<div>
      <input class="command hidden" value="qwen3:30b-a3b-q8_0" />
    <p  class="col-span-2 text-neutral-500 text-[13px]">32GB</p>
</div>
<div>
      <input class="command hidden" value="qwen3:235b-cloud" />
    <p  class="col-span-2 text-neutral-500 text-[13px]">-</p>
    <p  class="col-span-2 text-neutral-500 text-[13px]">256K</p>
</div>
"#;

    #[test]
    fn search_results() {
        let hits = parse_search(SEARCH);
        let names: Vec<&str> = hits.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, ["qwen3", "nomic-embed-text"]);
        assert_eq!(hits[0].downloads, 48_358_195);
        assert_eq!(hits[0].capabilities, ["thinking", "tools"]);
        assert!(hits[1].capabilities.contains(&"embedding".to_string()));
    }

    #[test]
    fn tag_list() {
        let tags = parse_tags(TAGS, "qwen3");
        let got: Vec<(&str, f64, f64, f64)> = tags.iter().map(|t| (t.tag.as_str(), t.params_b, t.active_b, t.size_gb)).collect();
        assert_eq!(got, [("4b", 4.0, 4.0, 2.5), ("0.6b", 0.6, 0.6, 0.523), ("30b-a3b-q8_0", 30.0, 3.0, 32.0)]);
    }

    #[test]
    fn sizes_and_params() {
        assert_eq!(parse_size_gb("1.4GB"), Some(1.4));
        assert_eq!(parse_size_gb("-"), None);
        assert_eq!(parse_size_gb("40K"), None);
        assert_eq!(params_of("e2b"), Some((2.0, 2.0)));
        assert_eq!(params_of("270m"), Some((0.27, 0.27)));
        assert_eq!(params_of("latest"), None);
        assert_eq!(params_of("120b-cloud"), None);
        assert_eq!(params_of("30b-a3b-instruct-2507-q4_K_M"), Some((30.0, 3.0)));
        assert_eq!(params_of("8b-instruct-q4_0"), Some((8.0, 8.0)));
    }

    #[test]
    fn plain_tags_and_quants() {
        assert!(is_plain("4b") && is_plain("30b-a3b") && is_plain("0.6b"));
        assert!(!is_plain("30b-a3b-q8_0") && !is_plain("35b-a3b-mtp-q4_K_M") && !is_plain("8b-instruct"));
        assert_eq!(quant_in("30b-a3b-q8_0").as_deref(), Some("Q8_0"));
        assert_eq!(quant_in("8b-instruct-fp16").as_deref(), Some("FP16"));
        assert_eq!(quant_in("35b-a3b-coding-nvfp4").as_deref(), Some("NVFP4"));
        assert_eq!(quant_in("4b"), None);
        assert_eq!(quant_in("35b-a3b-mtp"), None);
    }

    #[test]
    fn names() {
        assert!(safe_name("qwen3"));
        assert!(safe_name("deepseek-r1"));
        assert!(!safe_name("../x"));
        assert!(!safe_name("a/b"));
        assert!(!safe_name("a:b"));
    }
}
