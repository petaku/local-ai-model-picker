# Local AI Model Picker – project context

Windows desktop app (Rust + Slint, Fluent style) that detects the machine's CPU / RAM / GPU VRAM
and recommends local LLMs that fit. The user can edit VRAM and RAM by hand. Owner speaks Thai;
UI and code are in English, replies to the user in Thai.

## Layout
- `src/hardware.rs` – CPU/RAM via `sysinfo` 0.30 (`refresh_cpu`, not `refresh_cpu_all`); GPU/VRAM via DXGI
  (`DedicatedVideoMemory`, 64-bit correct). Skips software adapters, de-dupes identical adapters.
- `src/catalog.rs` – static model list (`MODELS`) and quant table (`QUANTS`, GB per billion params). Edit here to add models.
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
- Texts: `lang/<code>.txt` (`key=value` per line, UTF-8, 26 keys), embedded with `include_str!` in `src/i18n.rs`, which also holds the
  language list (menu order, native names, RTL flag), Windows UI-language detection, and the saved choice.
  Placeholders are `{name}` (e.g. `{count}`, `{vram}`, `{tag}`) and must match English in every language.
- Adding a key = add it to **all 14 files** in the same change. `cargo test` enforces identical key sets, matching placeholders and
  non-empty values.
- Default language: saved choice (`%APPDATA%\LocalAiModelPicker\settings.txt`, `language=<code>`) → Windows UI language if supported → English.
  `MODEL_PICKER_LANG=<code>` overrides everything for testing and is never saved.
- Not translated on purpose: the product name, the "Language" label next to the menu (stays English so anyone can find it),
  `CPU`/`RAM`/`GPU` labels, model names/tags, and the per-model `note` in `src/catalog.rs` (English only).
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
- Current version **0.3.0** (0.2.0 = first GUI release; 0.3.0 adds icon, Copy button, Rating, 14 languages, installer). Semver, pre-1.0.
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

## Not done / ideas
- Clicking through the GUI (GPU switch, manual VRAM, task filter) was not exercised by hand; only launch + screenshot were checked.
  The Copy button was verified (clipboard held `llama3.2:1b`).
- Rating meaning was chosen by the assistant (suitability for this machine); the user may want benchmark-based or per-model ratings instead.
- The project was moved to `D:\Work\My Project\local-ai-model-picker` and rebuilt there (it builds fine; `target/` was not moved).
- Not tested on a machine without the VC++ runtime after the static-CRT change.
- Possible: copy full `ollama run` command as an option, NVIDIA/AMD vendor-specific notes, bigger catalog, Thai UI text.
