//! One small blocking HTTP GET shared by the online searches. Call from a worker thread.

use std::io::Read;

const MAX_RESPONSE_BYTES: u64 = 8 << 20;

/// GET `url` with `query` parameters; a generic User-Agent, 15 s timeout, 8 MiB cap.
pub fn get_text(url: &str, query: &[(&str, &str)]) -> Result<String, String> {
    let mut req = ureq::get(url).timeout(std::time::Duration::from_secs(15)).set("User-Agent", "LocalAiModelPicker");
    for (k, v) in query {
        req = req.query(k, v);
    }
    let resp = req.call().map_err(|e| e.to_string())?;
    let mut text = String::new();
    resp.into_reader().take(MAX_RESPONSE_BYTES).read_to_string(&mut text).map_err(|e| e.to_string())?;
    Ok(text)
}
