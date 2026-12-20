#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Task {
    General,
    Coding,
    Reasoning,
    Vision,
}

pub struct Model {
    pub name: &'static str,
    /// Ollama tag (default quantization is ~Q4_K_M).
    pub ollama: &'static str,
    /// Total parameters, in billions.
    pub params_b: f64,
    /// Parameters active per token (differs from total for MoE models).
    pub active_b: f64,
    pub task: Task,
    pub note: &'static str,
}

const fn m(
    name: &'static str,
    ollama: &'static str,
    params_b: f64,
    active_b: f64,
    task: Task,
    note: &'static str,
) -> Model {
    Model { name, ollama, params_b, active_b, task, note }
}

use Task::*;

/// Approximate catalog. Edit freely: sizes are computed from `params_b`.
pub static MODELS: &[Model] = &[
    m("Qwen3 0.6B", "qwen3:0.6b", 0.6, 0.6, General, "tiny, very fast"),
    m("Llama 3.2 1B", "llama3.2:1b", 1.2, 1.2, General, "tiny"),
    m("Gemma 3 1B", "gemma3:1b", 1.0, 1.0, General, "tiny"),
    m("Llama 3.2 3B", "llama3.2:3b", 3.2, 3.2, General, "small, good for low-end PCs"),
    m("Qwen3 4B", "qwen3:4b", 4.0, 4.0, General, "strong for its size"),
    m("Gemma 3 4B", "gemma3:4b", 4.3, 4.3, Vision, "multimodal"),
    m("Llama 3.1 8B", "llama3.1:8b", 8.0, 8.0, General, "solid all-rounder"),
    m("Qwen3 8B", "qwen3:8b", 8.2, 8.2, General, "multilingual (good Thai support)"),
    m("Gemma 3 12B", "gemma3:12b", 12.2, 12.2, Vision, "multimodal"),
    m("Phi-4 14B", "phi4:14b", 14.7, 14.7, Reasoning, "strong reasoning/STEM"),
    m("Qwen3 14B", "qwen3:14b", 14.8, 14.8, General, "multilingual"),
    m("Mistral Small 3.2 24B", "mistral-small3.2:24b", 24.0, 24.0, General, "strong general model"),
    m("Gemma 3 27B", "gemma3:27b", 27.0, 27.0, Vision, "multimodal"),
    m("Qwen3 32B", "qwen3:32b", 32.8, 32.8, General, "high quality"),
    m("Qwen3 30B-A3B (MoE)", "qwen3:30b", 30.5, 3.3, General, "MoE: fast despite size, needs memory"),
    m("gpt-oss 20B (MoE)", "gpt-oss:20b", 21.0, 3.6, Reasoning, "MoE, ~13 GB native 4-bit"),
    m("gpt-oss 120B (MoE)", "gpt-oss:120b", 117.0, 5.1, Reasoning, "MoE, workstation class"),
    m("Llama 3.3 70B", "llama3.3:70b", 70.6, 70.6, General, "needs 48GB+ VRAM or lots of RAM"),
    m("DeepSeek-R1 Distill 7B", "deepseek-r1:7b", 7.6, 7.6, Reasoning, "chain-of-thought"),
    m("DeepSeek-R1 Distill 14B", "deepseek-r1:14b", 14.8, 14.8, Reasoning, "chain-of-thought"),
    m("DeepSeek-R1 Distill 32B", "deepseek-r1:32b", 32.8, 32.8, Reasoning, "chain-of-thought"),
    m("Qwen2.5-Coder 3B", "qwen2.5-coder:3b", 3.1, 3.1, Coding, "autocomplete-sized"),
    m("Qwen2.5-Coder 7B", "qwen2.5-coder:7b", 7.6, 7.6, Coding, ""),
    m("Qwen2.5-Coder 14B", "qwen2.5-coder:14b", 14.8, 14.8, Coding, ""),
    m("Qwen2.5-Coder 32B", "qwen2.5-coder:32b", 32.8, 32.8, Coding, "best open coder in this list"),
    m("Qwen2.5-VL 7B", "qwen2.5vl:7b", 8.3, 8.3, Vision, "image understanding"),
    m("Llama 3.2 Vision 11B", "llama3.2-vision:11b", 10.7, 10.7, Vision, "image understanding"),
];

/// Quantizations, best quality first: (label, GB of weights per billion params).
pub const QUANTS: &[(&str, f64)] = &[("Q8_0", 1.07), ("Q5_K_M", 0.71), ("Q4_K_M", 0.61)];
