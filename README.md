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

## Translations

Texts live in `lang/<code>.txt` (`key=value` per line). English fills any missing key. When adding a key, add it to all
14 files in the same change; `cargo test` checks that the key sets and placeholders are identical.

The translations were written by an AI assistant and have **not** been reviewed by native speakers. The least certain are
Burmese, Khmer, Lao and Hindi. Corrections are welcome.

For testing, set `MODEL_PICKER_LANG=<code>` to force a language without saving it.

## Layout

- `src/hardware.rs`: CPU/RAM and GPU/VRAM detection
- `src/catalog.rs`: model catalog; sizes are computed from parameter counts
- `src/recommend.rs`: fit logic (GPU / GPU+RAM / CPU) and rating
- `src/i18n.rs`, `lang/*.txt`: translations, language detection and saved choice
- `ui/app.slint`: UI
- `installer/`: Inno Setup script and build script
- `tools/make-icon.ps1`: regenerates `assets/icon.ico` and `assets/icon.png`

See [RELEASE_NOTES.md](RELEASE_NOTES.md) for what changed in each version.
