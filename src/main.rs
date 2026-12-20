#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod hardware;
mod hf;
mod i18n;
mod net;
mod ollama;
mod recommend;

use catalog::{Catalog, Loaded, Task};
use hardware::Hardware;
use i18n::Strings;
use recommend::{recommend, Budget, Fit};
use slint::{ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

slint::include_modules!();

#[derive(Clone, Copy, PartialEq)]
enum Source {
    HuggingFace,
    Ollama,
}

enum OnlineData {
    Hf(Vec<hf::Repo>),
    Ollama(Vec<ollama::Entry>),
}

/// Search results currently shown instead of the built-in list.
struct OnlineView {
    query: String,
    data: OnlineData,
}

impl OnlineView {
    fn len(&self) -> usize {
        match &self.data {
            OnlineData::Hf(r) => r.len(),
            OnlineData::Ollama(e) => e.len(),
        }
    }

    /// Prefix of the translation keys (`hf_info`/`hf_none`/`hf_failed`, `ollama_…`).
    fn key_prefix(&self) -> &'static str {
        match &self.data {
            OnlineData::Hf(_) => "hf",
            OnlineData::Ollama(_) => "ollama",
        }
    }
}

struct State {
    hw: Hardware,
    strings: RefCell<Strings>,
    loaded: RefCell<Loaded>,
    updating: Cell<bool>,
    online: RefCell<Option<OnlineView>>,
    searching: Cell<bool>,
}

thread_local! {
    /// The UI thread's state, reachable from `invoke_from_event_loop` callbacks (the download runs on a worker thread).
    static STATE: RefCell<Option<Rc<State>>> = const { RefCell::new(None) };
}

fn parse_gb(s: &str) -> Option<f64> {
    let s = s.trim().to_ascii_lowercase();
    let s = s.trim_end_matches("gb").trim_end_matches('g').trim();
    s.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

fn task_from_index(i: i32) -> Option<Task> {
    match i {
        1 => Some(Task::General),
        2 => Some(Task::Coding),
        3 => Some(Task::Reasoning),
        4 => Some(Task::Vision),
        _ => None,
    }
}

fn task_key(t: Task) -> &'static str {
    match t {
        Task::General => "task_general",
        Task::Coding => "task_coding",
        Task::Reasoning => "task_reasoning",
        Task::Vision => "task_vision",
    }
}

fn string_model(items: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(items.into_iter().map(SharedString::from).collect::<Vec<_>>()))
}

fn make_row(s: &Strings, name: &str, quant: &str, size_gb: f64, fit: Fit, stars: u8, task: Task, cmd: String, note: String) -> Row {
    let n = stars as usize;
    Row {
        name: name.into(),
        quant: quant.into(),
        size: format!("{size_gb:.1} GB").into(),
        fit: s
            .get(match fit {
                Fit::Gpu => "fit_gpu",
                Fit::Partial => "fit_partial",
                Fit::Cpu => "fit_cpu",
            })
            .into(),
        fit_level: match fit {
            Fit::Gpu => 0,
            Fit::Partial => 1,
            Fit::Cpu => 2,
        },
        rating: format!("{}{}", "★".repeat(n), "☆".repeat(5 - n)).into(),
        task: s.get(task_key(task)).into(),
        cmd: cmd.into(),
        note: note.into(),
    }
}

fn catalog_rows(cat: &Catalog, b: &Budget, task: Option<Task>, s: &Strings) -> Vec<Row> {
    recommend(cat, b, task)
        .iter()
        .map(|r| make_row(s, &r.model.name, r.quant, r.size_gb, r.fit, r.rating(), r.model.task, r.model.ollama.clone(), r.model.note.clone()))
        .collect()
}

/// Q4_K_M is about 0.61 GB per billion parameters; IQ4_XS about 0.57.
const MIN_GB_PER_B: f64 = 0.55;

/// One row per Hugging Face repo: its best quantization that fits, with the real file size.
fn hf_rows(repos: &[hf::Repo], b: &Budget, task: Option<Task>, s: &Strings) -> Vec<Row> {
    let mut rows: Vec<(Fit, Row)> = Vec::new();
    for repo in repos.iter().filter(|r| task.map_or(true, |t| r.task == t)) {
        // Only ~Q4 and better (>= 0.55 GB per billion params): a 1-2 bit quant would "fit" anywhere but is not worth running.
        let mut cands: Vec<&hf::Quant> = repo.quants.iter().filter(|q| q.size_gb >= repo.params_b * MIN_GB_PER_B).collect();
        if cands.is_empty() {
            cands = repo.quants.iter().collect();
        }
        let sizes: Vec<f64> = cands.iter().map(|q| q.size_gb).collect();
        let Some((i, fit)) = recommend::pick_sized(repo.params_b, &sizes, b) else { continue };
        let q = cands[i];
        let stars = recommend::rating_of(repo.params_b, repo.params_b, fit);
        let note = format!("{} downloads", short_count(repo.downloads));
        rows.push((fit, make_row(s, &repo.id, &q.name, q.size_gb, fit, stars, repo.task, format!("hf.co/{}:{}", repo.id, q.name), note)));
    }
    // Best fit tier first; within a tier keep Hugging Face's most-downloaded-first order.
    rows.sort_by_key(|(fit, _)| *fit);
    rows.into_iter().map(|(_, r)| r).collect()
}

/// One row per Ollama library model: the largest sized tag that fits on the GPU, else the largest usable one on GPU+RAM / CPU.
fn ollama_rows(entries: &[ollama::Entry], b: &Budget, task: Option<Task>, s: &Strings) -> Vec<Row> {
    let mut rows: Vec<(Fit, Row)> = Vec::new();
    for e in entries.iter().filter(|e| task.map_or(true, |t| e.task == t)) {
        // Real sizes only count from ~Q4 up; the cheaper quants (and tiny sizes of big families) are not worth recommending.
        let mut cands: Vec<&ollama::Tag> = e.tags.iter().filter(|t| t.size_gb >= t.params_b * MIN_GB_PER_B).collect();
        // Biggest model first; at the same size Ollama's default (plain) tag before variants, then the larger file.
        cands.sort_by(|a, b| {
            b.params_b.total_cmp(&a.params_b).then(b.plain.cmp(&a.plain)).then(b.size_gb.total_cmp(&a.size_gb))
        });
        let fit_of = |t: &ollama::Tag| recommend::pick_sized(t.params_b, &[t.size_gb], b).map(|(_, f)| f);
        let pick = cands
            .iter()
            .find(|t| fit_of(t) == Some(Fit::Gpu))
            .or_else(|| cands.iter().find(|t| fit_of(t).is_some_and(|f| recommend::usable(f, t.active_b))));
        let Some(t) = pick else { continue };
        let fit = fit_of(t).unwrap_or(Fit::Cpu);
        let full = format!("{}:{}", e.name, t.tag);
        let stars = recommend::rating_of(t.params_b, t.active_b, fit);
        let note = format!("{} downloads", short_count(e.downloads));
        // A bare size tag pulls Ollama's default quantization, usually ~Q4.
        let quant = t.quant.as_deref().unwrap_or("~Q4");
        rows.push((fit, make_row(s, &full, quant, t.size_gb, fit, stars, e.task, full.clone(), note)));
    }
    rows.sort_by_key(|(fit, _)| *fit);
    rows.into_iter().map(|(_, r)| r).collect()
}

fn short_count(n: u64) -> String {
    match n {
        n if n >= 1_000_000 => format!("{:.1}M", n as f64 / 1e6),
        n if n >= 1_000 => format!("{:.1}K", n as f64 / 1e3),
        n => n.to_string(),
    }
}

fn refresh(ui: &AppWindow, st: &State) {
    let s = st.strings.borrow();
    let loaded = st.loaded.borrow();
    let vram = parse_gb(&ui.get_vram_text());
    let ram = parse_gb(&ui.get_ram_text());
    let (Some(vram), Some(ram)) = (vram, ram) else {
        ui.set_status(s.get("status_invalid").into());
        ui.set_status_error(true);
        ui.set_rows(ModelRc::new(VecModel::<Row>::default()));
        return;
    };

    let budget = Budget { vram_gb: vram, ram_gb: ram };
    let task = task_from_index(ui.get_task_index());
    let rows: Vec<Row> = match st.online.borrow().as_ref() {
        Some(OnlineView { data: OnlineData::Hf(repos), .. }) => hf_rows(repos, &budget, task, &s),
        Some(OnlineView { data: OnlineData::Ollama(entries), .. }) => ollama_rows(entries, &budget, task, &s),
        None => catalog_rows(&loaded.catalog, &budget, task, &s),
    };

    ui.set_status_error(false);
    ui.set_status(
        s.fmt(
            "status_summary",
            &[
                ("count", rows.len().to_string()),
                ("vram", format!("{vram:.1}")),
                ("ram", format!("{ram:.1}")),
            ],
        )
        .into(),
    );
    ui.set_rows(ModelRc::new(VecModel::from(rows)));
}

/// The "Model list: N models, data dated D. Last fetched: T" line (plus a warning if a custom file was ignored).
fn update_catalog_info(ui: &AppWindow, st: &State) {
    let s = st.strings.borrow();
    if let Some(view) = st.online.borrow().as_ref() {
        ui.set_hf_active(true);
        let key = format!("{}_{}", view.key_prefix(), if view.len() == 0 { "none" } else { "info" });
        let info = s.fmt(&key, &[("count", view.len().to_string()), ("query", view.query.clone())]);
        ui.set_catalog_info(info.into());
        return;
    }
    ui.set_hf_active(false);
    let loaded = st.loaded.borrow();
    let dash = |v: &str| if v.is_empty() { "-".to_string() } else { v.to_string() };
    let fetched = loaded.fetched.clone().unwrap_or_else(|| s.get("fetched_never").to_string());
    let mut info = s.fmt(
        "catalog_info",
        &[
            ("count", loaded.catalog.models.len().to_string()),
            ("updated", dash(&loaded.catalog.updated)),
            ("fetched", fetched),
        ],
    );
    if let Some(e) = &loaded.error {
        info.push_str("  ");
        info.push_str(&s.fmt("custom_ignored", &[("error", e.clone())]));
    }
    ui.set_catalog_info(info.into());
}

/// Push every translatable text into the UI (called at start and on language change).
fn apply_language(ui: &AppWindow, st: &State, code: &str) {
    *st.strings.borrow_mut() = Strings::load(code);
    {
        let s = st.strings.borrow();
        let t = ui.global::<T>();
        t.set_rtl(i18n::index_of(code).map_or(false, |i| i18n::LANGS[i].rtl));
        t.set_font_family(i18n::font_for(code).into());
        t.set_vram_label(s.get("vram_label").into());
        t.set_ram_label(s.get("ram_label").into());
        t.set_task_label(s.get("task_label").into());
        t.set_task_names(string_model(
            ["task_all", "task_general", "task_coding", "task_reasoning", "task_vision"]
                .iter()
                .map(|k| s.get(k).to_string())
                .collect(),
        ));
        t.set_col_model(s.get("col_model").into());
        t.set_col_quant(s.get("col_quant").into());
        t.set_col_size(s.get("col_size").into());
        t.set_col_runs_on(s.get("col_runs_on").into());
        t.set_col_rating(s.get("col_rating").into());
        t.set_col_task(s.get("col_task").into());
        t.set_col_command(s.get("col_command").into());
        t.set_copy(s.get("copy").into());
        t.set_update_button(s.get("update_button").into());
        t.set_updating(s.get("updating").into());
        t.set_hf_search(s.get("hf_search").into());
        t.set_hf_searching(s.get("hf_searching").into());
        t.set_hf_clear(s.get("hf_clear").into());
        t.set_ollama_search(s.get("ollama_search").into());
        t.set_search_placeholder(s.get("search_placeholder").into());

        ui.set_cpu_info(
            format!(
                "{} ({})",
                st.hw.cpu_name,
                s.fmt("threads", &[("n", st.hw.cpu_threads.to_string())])
            )
            .into(),
        );
        ui.set_ram_info(format!("{:.1} GB", st.hw.ram_total_gb).into());

        let names: Vec<String> = if st.hw.gpus.is_empty() {
            vec![s.get("gpu_none").to_string()]
        } else {
            st.hw
                .gpus
                .iter()
                .map(|g| s.fmt("gpu_vram", &[("name", g.name.clone()), ("vram", format!("{:.1}", g.vram_gb))]))
                .collect()
        };
        ui.set_gpus(string_model(names));
    }
    update_catalog_info(ui, st);
    refresh(ui, st);
}

/// Download the model list on a worker thread; apply the result back on the UI thread.
fn start_update(ui: &AppWindow, st: &State) {
    if st.updating.replace(true) {
        return;
    }
    ui.set_catalog_busy(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result: Result<(String, Catalog), String> = catalog::fetch();
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let Some(st) = STATE.with(|s| s.borrow().clone()) else { return };
            st.updating.set(false);
            ui.set_catalog_busy(false);
            let msg = match result {
                Ok((text, cat)) => {
                    let now = catalog::now_string();
                    match catalog::save_fetched(&text, &now) {
                        Ok(()) => {
                            let count = cat.models.len();
                            *st.loaded.borrow_mut() = Loaded {
                                catalog: cat,
                                error: None,
                                fetched: Some(now),
                            };
                            update_catalog_info(&ui, &st);
                            refresh(&ui, &st);
                            Ok(st.strings.borrow().fmt("update_ok", &[("count", count.to_string())]))
                        }
                        Err(e) => Err(e),
                    }
                }
                Err(e) => Err(e),
            };
            match msg {
                Ok(m) => {
                    ui.set_status_error(false);
                    ui.set_status(m.into());
                }
                Err(e) => {
                    ui.set_status_error(true);
                    ui.set_status(st.strings.borrow().fmt("update_failed", &[("error", e)]).into());
                }
            }
        });
    });
}

/// Search Hugging Face or the Ollama library on a worker thread; show the result in the table when it arrives.
fn start_online_search(ui: &AppWindow, st: &State, source: Source, query: String) {
    let query = query.trim().to_string();
    if query.is_empty() {
        ui.set_status_error(true);
        ui.set_status(st.strings.borrow().get("hf_empty_query").into());
        return;
    }
    if st.searching.replace(true) {
        return;
    }
    ui.set_hf_busy(true);
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let result: Result<OnlineData, String> = match source {
            Source::HuggingFace => hf::search(&query).map(OnlineData::Hf),
            Source::Ollama => ollama::search(&query).map(OnlineData::Ollama),
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let Some(st) = STATE.with(|s| s.borrow().clone()) else { return };
            st.searching.set(false);
            ui.set_hf_busy(false);
            match result {
                Ok(data) => {
                    *st.online.borrow_mut() = Some(OnlineView { query, data });
                    update_catalog_info(&ui, &st);
                    refresh(&ui, &st);
                }
                Err(e) => {
                    let key = if source == Source::Ollama { "ollama_failed" } else { "hf_failed" };
                    ui.set_status_error(true);
                    ui.set_status(st.strings.borrow().fmt(key, &[("error", e)]).into());
                }
            }
        });
    });
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let st = Rc::new(State {
        hw: hardware::detect(),
        strings: RefCell::new(Strings::load(i18n::FALLBACK)),
        loaded: RefCell::new(catalog::load()),
        updating: Cell::new(false),
        online: RefCell::new(None),
        searching: Cell::new(false),
    });
    STATE.with(|s| *s.borrow_mut() = Some(st.clone()));

    ui.set_app_version(env!("CARGO_PKG_VERSION").into());
    ui.global::<T>().set_languages(string_model(i18n::LANGS.iter().map(|l| l.native.to_string()).collect()));

    let best = st
        .hw
        .best_gpu()
        .and_then(|b| st.hw.gpus.iter().position(|g| std::ptr::eq(g, b)))
        .unwrap_or(0);
    ui.set_gpu_index(best as i32);
    ui.set_vram_text(format!("{:.1}", st.hw.best_gpu().map_or(0.0, |g| g.vram_gb)).into());
    ui.set_ram_text(format!("{:.1}", st.hw.ram_total_gb).into());

    let initial = i18n::initial_language();
    ui.global::<T>().set_language_index(i18n::index_of(initial).unwrap_or(0) as i32);
    apply_language(&ui, &st, initial);

    ui.on_language_selected({
        let ui = ui.as_weak();
        let st = st.clone();
        move |i| {
            let ui = ui.unwrap();
            if let Some(l) = i18n::LANGS.get(i as usize) {
                i18n::save_language(l.code);
                apply_language(&ui, &st, l.code);
            }
        }
    });
    ui.on_gpu_selected({
        let ui = ui.as_weak();
        let st = st.clone();
        move |i| {
            let ui = ui.unwrap();
            if let Some(g) = st.hw.gpus.get(i as usize) {
                ui.set_vram_text(format!("{:.1}", g.vram_gb).into());
                refresh(&ui, &st);
            }
        }
    });
    ui.on_changed({
        let ui = ui.as_weak();
        let st = st.clone();
        move || refresh(&ui.unwrap(), &st)
    });
    ui.on_update_catalog({
        let ui = ui.as_weak();
        let st = st.clone();
        move || start_update(&ui.unwrap(), &st)
    });
    ui.on_hf_search({
        let ui = ui.as_weak();
        let st = st.clone();
        move |q| start_online_search(&ui.unwrap(), &st, Source::HuggingFace, q.to_string())
    });
    ui.on_ollama_search({
        let ui = ui.as_weak();
        let st = st.clone();
        move |q| start_online_search(&ui.unwrap(), &st, Source::Ollama, q.to_string())
    });
    ui.on_hf_clear({
        let ui = ui.as_weak();
        let st = st.clone();
        move || {
            let ui = ui.unwrap();
            *st.online.borrow_mut() = None;
            update_catalog_info(&ui, &st);
            refresh(&ui, &st);
        }
    });
    ui.on_copy_model({
        let ui = ui.as_weak();
        let st = st.clone();
        move |tag| {
            let ui = ui.unwrap();
            let s = st.strings.borrow();
            match arboard::Clipboard::new().and_then(|mut c| c.set_text(tag.to_string())) {
                Ok(()) => {
                    ui.set_status_error(false);
                    ui.set_status(s.fmt("status_copied", &[("tag", tag.to_string())]).into());
                }
                Err(e) => {
                    ui.set_status_error(true);
                    ui.set_status(s.fmt("status_copy_failed", &[("error", e.to_string())]).into());
                }
            }
        }
    });

    // Testing only: search right at startup (`MODEL_PICKER_HF_QUERY=qwen` or `MODEL_PICKER_OLLAMA_QUERY=qwen`), so no typing is needed.
    for (var, source) in [("MODEL_PICKER_HF_QUERY", Source::HuggingFace), ("MODEL_PICKER_OLLAMA_QUERY", Source::Ollama)] {
        if let Some(q) = std::env::var(var).ok().filter(|q| !q.is_empty()) {
            ui.set_hf_query(q.clone().into());
            start_online_search(&ui, &st, source, q);
            break;
        }
    }

    ui.run()
}
