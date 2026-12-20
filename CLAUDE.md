# Local AI Model Picker – project context

Windows desktop app (Rust + Slint, Fluent style) that detects the machine's CPU / RAM / GPU VRAM
and recommends local LLMs that fit. The user can edit VRAM and RAM by hand. Owner speaks Thai;
UI and code are in English, replies to the user in Thai.

## Layout
- `src/hardware.rs` – CPU/RAM via `sysinfo` 0.30 (`refresh_cpu`, not `refresh_cpu_all`); GPU/VRAM via DXGI
  (`DedicatedVideoMemory`, 64-bit correct). Skips software adapters, de-dupes identical adapters.
- `data/catalog.json` + `src/catalog.rs` – the model list is **data**, not code. JSON (`version`, `updated`, `notes`, `quants`, `models`) is embedded
  with `include_str!` as the default; `Catalog::parse` validates it (positive params, `active_b <= params_b`, non-empty names, known `task`; quants are
  sorted best-first). Add/edit models in the JSON, not in Rust. The shipped values were written from memory and are NOT verified against ollama.com.
  Loading precedence (`catalog::load`): `MODEL_PICKER_CATALOG=<path>` (testing) → `%APPDATA%\LocalAiModelPicker\catalog.json` (downloaded or user-made;
  a *downloaded* copy, i.e. one with `catalog.meta`, older than the embedded `updated` is ignored) → embedded. A bad custom file is ignored and the
  reason is shown in the UI.
- **Update model list** button: `catalog::fetch` (blocking `ureq` 2 with rustls, 15 s timeout, 1 MiB cap, validated before use) runs on a worker thread;
  the result is applied on the UI thread through `upgrade_in_event_loop` and a `thread_local STATE`. URL = `catalog::DEFAULT_URL`
  (raw.githubusercontent.com …/main/data/catalog.json), overridable with `MODEL_PICKER_CATALOG_URL` (testing). On success the exact text is saved to
  `catalog.json` and `catalog.meta` (`fetched=YYYY-MM-DD HH:MM`, local time via `GetLocalTime`). **The button only works once `data/catalog.json` is
  on the `main` branch of the GitHub repo** (404 before that); keep the repo copy as the source of truth and bump its `updated` date when editing.
- `src/hf.rs` – **Search Hugging Face**: blocking `ureq` (worker thread, 15 s timeout, 8 MiB cap, `User-Agent: LocalAiModelPicker`, no token). `search` =
  `GET /api/models?search=…&filter=gguf&sort=downloads&direction=-1&limit=12`, then `GET /api/models/<id>?blobs=true` per repo in parallel (`thread::scope`);
  repo ids are validated before going into a URL. `gguf.total` = params, `siblings[].size` = real bytes; quant name parsed from the filename
  (`quant_of`, keeps `UD-` prefix), shards summed; `mmproj`/`mtp`/`imatrix`/`draft` files ignored (an `mtp-…-Q4_0.gguf` once showed up as a 0.4 GB "4B model");
  gated/private/no-`gguf.total` repos dropped. `recommend::pick_sized` (real sizes) and `rating_of` are shared with the built-in path; `main.rs::hf_rows` only
  offers quants ≥ 0.55 GB/B (~Q4+). Results replace the table (`State.online`), **Built-in list** clears them; rows reuse `Row` with `cmd = hf.co/<repo>:<quant>`.
  Base URL override `MODEL_PICKER_HF_URL`, startup search `MODEL_PICKER_HF_QUERY` (both testing only). Rating assumes dense (MoE underrated); task is guessed
  from repo name/tags. **`ollama run hf.co/<repo>:<quant>` has NOT been verified** (Ollama not installed on the dev machine).
- `src/ollama.rs` – **Search Ollama library** by **scraping HTML** (no public API; `/api/tags` on ollama.com lists cloud models, not the library): `GET /search?q=`
  → `<li>` per model (`href="/library/<name>"`, `title="N downloads"`, badges), then `GET /library/<name>/tags` per model (max 8, parallel) → per tag a hidden
  `<input class="command hidden" value="<name>:<tag>">` followed by the size cell. Fragile by nature; tests use trimmed real markup (checked 2026-12-20), fix the
  parsers there when the site changes. Tag → params/active via `params_of` (`30b-a3b`, `e2b`, `270m`; cloud and `latest` skipped), `plain` = size tokens only,
  quant from the tag name else shown as `~Q4`. `main.rs::ollama_rows`: one row per model, sorted params desc → plain first → size desc, first GPU fit else first
  `recommend::usable` Partial/CPU; same ≥0.55 GB/B floor. Embedding models skipped; community `user/model` entries skipped. `net.rs` = shared GET.
  Overrides `MODEL_PICKER_OLLAMA_URL`, `MODEL_PICKER_OLLAMA_QUERY` (testing). Search state is `State.online` (`OnlineView` = Hf | Ollama).
- `src/recommend.rs` – fit logic: Gpu (fits in VRAM, 0.5 GB headroom) → Partial (Q4 across VRAM+RAM, needs ≥2 GB VRAM,
  active params ≤35B) → Cpu (RAM minus 4 GB headroom, active params ≤15B). MoE models use `active_b` for speed gating.
  `Rec::rating()` gives 1–5 stars: quality from effective size sqrt(params_b × active_b) (≤1.5B→1, ≤4.5→2, ≤9→3, ≤15→4, else 5),
  minus 1 when the fit is Partial/Cpu. It is a heuristic, not a benchmark.
- `src/i18n.rs` + `lang/*.txt` – translations, see "Languages (i18n)" below.
- `src/main.rs` – wires detection to the Slint UI; results refresh live on every edit. Copy button callback uses `arboard`
  and copies the model's Ollama tag (e.g. `llama3.2:1b`), then reports in the status line.
- `ui/app.slint` – UI (std-widgets, `fluent` style set in `build.rs`; follows system dark/light). Table columns:
  Model, Quant, Size, Runs on, Rating (★/☆ text), Task, Command + a Copy button per row (rightmost; can fall off-screen on
  narrow displays or when the window is wider than the screen).
- `assets/icon.{ico,png}` + `tools/make-icon.ps1` – icon (chip glyph on BMW Black Sapphire Metallic background);
  regenerate with `powershell -File tools\make-icon.ps1 -OutDir assets`. `build.rs` embeds the .ico via `winresource`.
- `.cargo/config.toml` – `+crt-static` so the exe runs without the VC++ Redistributable
  (a user hit `VCRUNTIME140.dll not found` before this). Verified: no VCRUNTIME/MSVCP/UCRT imports.

## Languages (i18n)
- 14 UI languages, same set as the Android app and the FineVolume Windows app: ar, my, zh, de, en, fr, hi, ja, km, ko, lo, pt, es, th.
  English is the fallback and fills any key a language lacks.
- Texts: `lang/<code>.txt` (`key=value` per line, UTF-8, 45 keys), embedded with `include_str!` in `src/i18n.rs`, which also holds the
  language list (menu order, native names, RTL flag), Windows UI-language detection, and the saved choice.
  Placeholders are `{name}` (e.g. `{count}`, `{vram}`, `{tag}`) and must match English in every language.
- Adding a key = add it to **all 14 files** in the same change. `cargo test` enforces identical key sets, matching placeholders and
  non-empty values.
- Default language: saved choice (`%APPDATA%\LocalAiModelPicker\settings.txt`, `language=<code>`) → Windows UI language if supported → English.
  `MODEL_PICKER_LANG=<code>` overrides everything for testing and is never saved.
- Not translated on purpose: the product name, the "Language" label next to the menu (stays English so anyone can find it),
  `CPU`/`RAM`/`GPU` labels, model names/tags, and the per-model `note` in `data/catalog.json` (English only).
  Network/file error text inside `{error}` comes from the library and is English.
- Arabic is RTL: the UI is mirrored with `FlexboxLayout` + `flex-direction: row-reverse` and right-aligned text (`T.rtl` in `ui/app.slint`).
  Native names are stored in logical order ("العربية"); the pasted spec showed it visually reversed.
- Fonts: `i18n::font_for` sets `default-font-family` for zh (Microsoft YaHei UI), ja (Yu Gothic UI), ko (Malgun Gothic) because the
  automatic fallback picked a font missing Simplified-Chinese glyphs (tofu boxes). Other scripts (ar, hi, my, km, lo, th) render fine on this machine.
- All translations were written by the assistant and have **not** been checked by native speakers. Least certain: my, km, lo, hi.
- Rendered and checked by screenshot (one run per language): all 14 start correctly. Not exercised by hand: switching language from the menu
  at runtime and the saved-choice file (both use the same `apply_language` path as startup).

## Installer
- Inno Setup 6 (already installed via winget: `JRSoftware.InnoSetup`, `C:\Program Files (x86)\Inno Setup 6\ISCC.exe`).
  Script: `installer/model-picker.iss`; build: `powershell -File installer\build-installer.ps1` (add `-SkipBuild` to reuse the existing exe).
  Output: `dist\ModelPicker-Setup-<version>.exe` (~6 MB, git-ignored). Version is read from `Cargo.toml` and passed as `/DAppVersion`.
- Per-user install by default (no admin prompt, `{autopf}` → `%LOCALAPPDATA%\Programs`), user can pick "all users"; x64 only, Windows 10+.
  Start Menu shortcut, optional desktop icon, uninstaller, optional launch after install. `AppId` GUID must never change (upgrades/uninstall).
- Wizard languages are only those Inno ships that match our set: en, ar, fr, de, ja, ko, pt, es. No Inno files exist for zh, th, hi, my, km, lo
  (the app itself still has all 14). Uninstall leaves `%APPDATA%\LocalAiModelPicker\settings.txt` (saved language) behind.
- Tested: silent install to a temp dir, exe version 0.3.0, Start Menu shortcut created, app launches from the install dir, silent uninstall removes
  files and shortcut. Not tested: the wizard UI by eye, "all users" (admin) mode, upgrade over an older version, Windows SmartScreen on a
  downloaded copy (the exe is unsigned, so SmartScreen will likely warn).

## Versioning
- Current version **0.4.0** (0.2.0 = first GUI release; 0.3.0 adds icon, Copy button, Rating, 14 languages, installer; 0.4.0 adds the model list as data, Update button, Hugging Face and Ollama library search). Semver, pre-1.0.
- Docs: `README.md` (English) and `README.th.md` (Thai) link to each other; `RELEASE_NOTES.md` has English then Thai sections per version.
  Keep README.md and README.th.md in sync, and add a new version section to RELEASE_NOTES.md (both languages) when bumping.
- Single source of truth: `version` in `Cargo.toml`. It flows to the exe's File/Product version (via `winresource` in `build.rs`)
  and to the window title and header label (`env!("CARGO_PKG_VERSION")` → `app-version` property in `ui/app.slint`).
  To release: bump `Cargo.toml`, rebuild, and tag the commit `v<version>`.

## Decisions
- Not literal WinUI 3: no stable Rust bindings (needs XAML + Windows App SDK). Slint `fluent` was chosen as the closest look.
- CLI mode was removed when the GUI was added (release build uses `windows_subsystem = "windows"`, no console).
- Sizes are estimates (weights + ~4–8K context). `ollama run <tag>` pulls ~Q4 even when QUANT shows Q5/Q8.

## Dev environment (this machine; redo on a new one)
- Rust installed via `winget install Rustlang.Rustup`; cargo is in `%USERPROFILE%\.cargo\bin` (may not be on PATH in new shells).
- Needs Visual Studio Build Tools with the C++ workload (`Microsoft.VisualStudio.2022.BuildTools`, `--add Microsoft.VisualStudio.Workload.VCTools`);
  VS 2019 Community alone lacked `link.exe`.
- First release build takes ~7 min (Slint); incremental ~2 min. Output: `target\release\model-picker.exe` (~10 MB).

## Git / GitHub
- Remote: `https://github.com/petaku/local-ai-model-picker.git`. That repo is **SHA-256**; a local repo must be created with
  `git init -b main --object-format=sha256` or push fails with "receiving end does not support this repository's hash algorithm".
- Push was rejected with GH007 (commit email is private). Fix by using a GitHub noreply address for the commit author, or by
  disabling "Block command line pushes that expose my email" in GitHub email settings. The user said they will commit/push themselves.
- This folder was originally inside a larger repo (`D:\Work\AI\Software Engineering`) with unrelated files; it has its own `.git` now.
  It has since been moved to `D:\Work\My Project\local-ai-model-picker` (user-prepared SHA-256 `.git`, no commits yet at the time);
  nothing in the code depends on absolute paths.

## Status after v0.3.0
- v0.3.0 is released (tag `v0.3.0`, GitHub release with installer + portable exe). Version 0.4.0 is bumped and its installer built, but **not committed,
  tagged or released yet** (see v0.4.0 in `RELEASE_NOTES.md`). Commits use the repo-local noreply email.
- Tested for the Update button: local test server → 28 models, `updated` 2026-12-31, fetched time shown and persisted across restart, files written;
  real GitHub URL → HTTP 404 shown in red and the list kept. Tests used a temporary `APPDATA` so the real user folder was not touched.
  Not tested: no network, a huge/slow response, language switching while a download is running.
- Tested for Hugging Face search (real huggingface.co, temporary `APPDATA`): query "qwen3 4b" → 12 repos, real sizes, rows with `hf.co/…` commands;
  Built-in list button restores the bundled list; unreachable server → red Thai error, list kept. Not tested: typing in the box by hand (a SendKeys attempt
  missed the window, so the startup env var was used), pressing Enter, gated repos live, the Ollama command itself, RTL layout of the new row.
- Tested for Ollama library search (real ollama.com): "qwen3" → 7 models, plain tags with real sizes; unreachable server → red error, list kept. Found and fixed:
  variants (`-mtp-`, `-nvfp4`, `-q8_0`) were chosen over plain tags and every row said `~Q4`. Not tested: the two search buttons by hand, narrow window (3 buttons
  + box on the min 860 px width), RTL.

## Not done / ideas
- Clicking through the GUI (GPU switch, manual VRAM, task filter) was not exercised by hand; only launch + screenshot were checked.
  The Copy button was verified (clipboard held `llama3.2:1b`).
- Rating meaning was chosen by the assistant (suitability for this machine); the user may want benchmark-based or per-model ratings instead.
- The project was moved to `D:\Work\My Project\local-ai-model-picker` and rebuilt there (it builds fine; `target/` was not moved).
- Not tested on a machine without the VC++ runtime after the static-CRT change.
- Possible: copy full `ollama run` command as an option, NVIDIA/AMD vendor-specific notes, bigger catalog, Thai UI text.
