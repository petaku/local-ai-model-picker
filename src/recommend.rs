use crate::catalog::{Catalog, Model, Task};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fit {
    /// Entire model + context fits in VRAM: fast.
    Gpu,
    /// Part of the layers on GPU, rest in RAM: usable but slower.
    Partial,
    /// Runs entirely on CPU from system RAM: slow.
    Cpu,
}

pub struct Rec<'a> {
    pub model: &'a Model,
    pub quant: &'a str,
    pub size_gb: f64,
    pub fit: Fit,
}

impl Rec<'_> {
    /// 1-5 stars: rough model quality (by effective size) minus a penalty for slow fits.
    pub fn rating(&self) -> u8 {
        rating_of(self.model.params_b, self.model.active_b, self.fit)
    }
}

/// Geometric mean of total and active params: MoE models sit between the two.
pub fn rating_of(params_b: f64, active_b: f64, fit: Fit) -> u8 {
    let eff = (params_b * active_b).sqrt();
    let quality: i32 = match eff {
        e if e <= 1.5 => 1,
        e if e <= 4.5 => 2,
        e if e <= 9.0 => 3,
        e if e <= 15.0 => 4,
        _ => 5,
    };
    let penalty = match fit {
        Fit::Gpu => 0,
        Fit::Partial | Fit::Cpu => 1,
    };
    (quality - penalty).clamp(1, 5) as u8
}

/// Partial/CPU only makes sense when per-token compute (active parameters) is small.
pub fn usable(fit: Fit, active_b: f64) -> bool {
    match fit {
        Fit::Gpu => true,
        Fit::Partial => active_b <= 35.0,
        Fit::Cpu => active_b <= 15.0,
    }
}

/// Choose among real file sizes (GB, largest first = best quality first): the best one that fits in VRAM,
/// otherwise the smallest one spread over VRAM+RAM or run on CPU. Returns the index and the fit.
pub fn pick_sized(params_b: f64, sizes_desc: &[f64], b: &Budget) -> Option<(usize, Fit)> {
    let vram = (b.vram_gb - 0.5).max(0.0);
    let ram = (b.ram_gb - 4.0).max(0.0);
    let oh = overhead_gb(params_b);
    if let Some(i) = sizes_desc.iter().position(|s| s + oh <= vram) {
        return Some((i, Fit::Gpu));
    }
    let last = sizes_desc.len().checked_sub(1)?;
    let total = sizes_desc[last] + oh;
    if vram >= 2.0 && total <= vram + ram {
        Some((last, Fit::Partial))
    } else if total <= ram {
        Some((last, Fit::Cpu))
    } else {
        None
    }
}

pub struct Budget {
    pub vram_gb: f64,
    pub ram_gb: f64,
}

/// KV cache + runtime overhead for a ~4-8K context, in GB.
fn overhead_gb(params_b: f64) -> f64 {
    0.6 + params_b.min(40.0) * 0.03
}

pub fn recommend<'a>(cat: &'a Catalog, b: &Budget, task: Option<Task>) -> Vec<Rec<'a>> {
    // Leave headroom for Windows and the GPU's own display use.
    let vram = (b.vram_gb - 0.5).max(0.0);
    let ram = (b.ram_gb - 4.0).max(0.0);

    let mut out = Vec::new();
    for model in &cat.models {
        if let Some(t) = task {
            if model.task != t {
                continue;
            }
        }
        let oh = overhead_gb(model.params_b);

        let mut pick: Option<Rec> = None;
        for qt in &cat.quants {
            let size = model.params_b * qt.gb_per_b;
            if size + oh <= vram {
                pick = Some(Rec { model, quant: &qt.name, size_gb: size, fit: Fit::Gpu });
                break;
            }
        }
        if pick.is_none() {
            let qt = &cat.quants[cat.quants.len() - 1];
            let size = model.params_b * qt.gb_per_b;
            let total = size + oh;
            if vram >= 2.0 && total <= vram + ram {
                pick = Some(Rec { model, quant: &qt.name, size_gb: size, fit: Fit::Partial });
            } else if total <= ram {
                pick = Some(Rec { model, quant: &qt.name, size_gb: size, fit: Fit::Cpu });
            }
        }
        if let Some(r) = pick {
            if usable(r.fit, model.active_b) {
                out.push(r);
            }
        }
    }

    // Best fit tier first, then bigger (higher quality) models first.
    out.sort_by(|a, b| {
        a.fit
            .cmp(&b.fit)
            .then(b.model.params_b.partial_cmp(&a.model.params_b).unwrap())
    });
    out
}
