# Local AI Model Picker

**English** · [ภาษาไทย](README.th.md)

Windows desktop app (Rust + [Slint](https://slint.dev), Fluent style) that detects your CPU, RAM and GPU VRAM
and recommends local LLMs that fit your machine. If detection is wrong (for example on laptops with switchable
graphics), type the VRAM or RAM yourself and the list updates instantly.

## Features

- **Automatic hardware detection**: CPU and RAM via `sysinfo`, GPU and dedicated VRAM via DXGI (correct above 4 GB).
- **Manual override**: edit GPU VRAM and system RAM; pick a different GPU from the list.
- **Model recommendations** from a built-in catalog (Qwen3, Llama, Gemma, Phi-4, DeepSeek-R1, Qwen2.5-Coder, gpt-oss, ...),
  grouped by where they run: **GPU** (fast), **GPU+RAM** (slower) or **CPU** (slow), with the best quantization that fits.
- **Rating** (1-5 stars): a rough suitability score for *this* machine (model size vs. speed). It is a heuristic, not a benchmark.
- **Task filter**: general, coding, reasoning, vision.
- **Update model list** button: downloads the latest model list from this repository (`data/catalog.json`) and shows when it was last fetched.
- **Search Hugging Face**: type a term (e.g. `qwen coder`) to search GGUF models on huggingface.co. Each result shows the best quantization (about Q4 or better)
  that fits your machine, with the **real file size** from Hugging Face, and a command like `ollama run hf.co/<user>/<repo>:<quant>`.
  **Search Ollama library** does the same for the official models on ollama.com/library (commands like `ollama run qwen3:4b`).
  **Built-in list** goes back to the bundled models.
- **Copy button**: copies the model's Ollama tag (e.g. `llama3.2:1b`) to the clipboard.
- **14 UI languages**: Arabic (right-to-left), Burmese, Chinese, German, English, French, Hindi, Japanese, Khmer, Korean, Lao,
  Portuguese, Spanish, Thai. The choice is remembered; the default follows the Windows UI language.
- **Single exe, no runtime needed**: the C runtime is linked statically, so no Visual C++ Redistributable is required.

## Install

Download `ModelPicker-Setup-<version>.exe` from the release page and run it. It installs for the current user by default
(no administrator prompt). The installer is not code-signed, so Windows SmartScreen may show a warning.

Or run the portable `model-picker.exe` directly.

## Use

1. Start the app: your CPU, RAM and GPU are detected automatically.
2. If the GPU VRAM or RAM is wrong, change the numbers (use `0` for no GPU).
3. Optionally filter by task, then pick a model and press **Copy**.
4. In a terminal: `ollama run <copied tag>`.

Sizes are estimates (weights plus roughly 4-8K context); real usage depends on the runtime. `ollama run <tag>` pulls a ~Q4
build by default, so pick a higher-quant tag on ollama.com when the table shows Q5 or Q8.

## Build

Requires Rust (MSVC toolchain) and Visual Studio Build Tools with the **Desktop development with C++** workload.

```powershell
cargo run --release
cargo test
```

Build the installer (requires [Inno Setup 6](https://jrsoftware.org/isinfo.php): `winget install JRSoftware.InnoSetup`):

```powershell
powershell -File installer\build-installer.ps1
```

This produces `dist\ModelPicker-Setup-<version>.exe`; the version comes from `Cargo.toml`.

## Model list

The models are data, not code: `data/catalog.json` (embedded in the exe as the default). Each entry has a name, an Ollama tag,
total and active parameters (billions), a task and a note; file sizes are computed from the parameters.

- **Update model list** downloads `https://raw.githubusercontent.com/petaku/local-ai-model-picker/main/data/catalog.json`, validates it,
  and stores it in `%APPDATA%\LocalAiModelPicker\catalog.json`. The window shows the model count, the date of the data and when it was last fetched.
  If the download or the file is invalid, the current list is kept and the error is shown.
- You can also place your own file with the same format at that path. A downloaded copy that is older than the list built into a newer app version is ignored.
- The shipped list was written from memory and is **not verified** against ollama.com. Check a tag before relying on it.

### Hugging Face search

Uses the public Hugging Face API (no account or token): the 12 most-downloaded GGUF repos for your term, then the file list of each.

- Sizes are real file sizes (split files are added up). Vision projector, draft and imatrix files are ignored.
- Gated and private repos are left out, because Ollama cannot pull them without a token.
- Only about-Q4-or-better quantizations are offered (at least 0.55 GB per billion parameters); a 1-2 bit quant is not recommended even if it fits.
- The rating treats every repo as a dense model (total parameters), so Mixture-of-Experts models are rated lower than they deserve.
  The task column is guessed from the repo name and tags.
- The `ollama run hf.co/...` form was written from memory of how Ollama pulls Hugging Face GGUF files and has **not been tried** here. Check it on your machine.
- The app never downloads model files itself; it only gives you the command.

### Ollama library search

Ollama has no public search API, so the app reads the web pages `ollama.com/search?q=...` and `ollama.com/library/<name>/tags` (up to 8 models per search).
**This depends on the site's markup: if ollama.com changes its pages, the search may return nothing until the parser is updated** (`src/ollama.rs` has tests built on real markup).

- Sizes are the download sizes listed on each tag page. One row per model: the largest size whose default (plain) tag fits your GPU, otherwise the largest
  usable on GPU+RAM or CPU. A bare size tag such as `qwen3:4b` pulls Ollama's default build, shown as `~Q4`.
- Only official library models are listed (not community `user/model` ones); embedding models and cloud-only tags are skipped.
- Mixture-of-Experts tags such as `30b-a3b` use their active parameters for the speed check, like the built-in list.
- The app only reads public pages and gives you the command; it downloads no model files.

## Translations

Texts live in `lang/<code>.txt` (`key=value` per line). English fills any missing key. When adding a key, add it to all
14 files in the same change; `cargo test` checks that the key sets and placeholders are identical.

The translations were written by an AI assistant and have **not** been reviewed by native speakers. The least certain are
Burmese, Khmer, Lao and Hindi. Corrections are welcome.

For testing, set `MODEL_PICKER_LANG=<code>` to force a language without saving it.

## Layout

- `src/hardware.rs`: CPU/RAM and GPU/VRAM detection
- `src/catalog.rs`, `data/catalog.json`: model list loading, validation and download; the data itself
- `src/hf.rs`, `src/ollama.rs`, `src/net.rs`: Hugging Face search, Ollama library search (web pages), shared HTTP GET
- `src/recommend.rs`: fit logic (GPU / GPU+RAM / CPU) and rating
- `src/i18n.rs`, `lang/*.txt`: translations, language detection and saved choice
- `ui/app.slint`: UI
- `installer/`: Inno Setup script and build script
- `tools/make-icon.ps1`: regenerates `assets/icon.ico` and `assets/icon.png`

See [RELEASE_NOTES.md](RELEASE_NOTES.md) for what changed in each version.
