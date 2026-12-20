#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalog;
mod hardware;
mod i18n;
mod recommend;

use catalog::Task;
use hardware::Hardware;
use i18n::Strings;
use recommend::{recommend, Budget, Fit};
use slint::{ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;

slint::include_modules!();

struct State {
    hw: Hardware,
    strings: RefCell<Strings>,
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

fn refresh(ui: &AppWindow, st: &State) {
    let s = st.strings.borrow();
    let vram = parse_gb(&ui.get_vram_text());
    let ram = parse_gb(&ui.get_ram_text());
    let (Some(vram), Some(ram)) = (vram, ram) else {
        ui.set_status(s.get("status_invalid").into());
        ui.set_status_error(true);
        ui.set_rows(ModelRc::new(VecModel::<Row>::default()));
        return;
    };

    let recs = recommend(&Budget { vram_gb: vram, ram_gb: ram }, task_from_index(ui.get_task_index()));
    let rows: Vec<Row> = recs
        .iter()
        .map(|r| Row {
            name: r.model.name.into(),
            quant: r.quant.into(),
            size: format!("{:.1} GB", r.size_gb).into(),
            fit: s
                .get(match r.fit {
                    Fit::Gpu => "fit_gpu",
                    Fit::Partial => "fit_partial",
                    Fit::Cpu => "fit_cpu",
                })
                .into(),
            fit_level: match r.fit {
                Fit::Gpu => 0,
                Fit::Partial => 1,
                Fit::Cpu => 2,
            },
            rating: {
                let n = r.rating() as usize;
                format!("{}{}", "★".repeat(n), "☆".repeat(5 - n)).into()
            },
            task: s.get(task_key(r.model.task)).into(),
            cmd: r.model.ollama.into(),
            note: r.model.note.into(),
        })
        .collect();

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
    refresh(ui, st);
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    let st = Rc::new(State { hw: hardware::detect(), strings: RefCell::new(Strings::load(i18n::FALLBACK)) });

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

    ui.run()
}
