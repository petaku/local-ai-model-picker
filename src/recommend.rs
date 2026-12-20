use crate::catalog::{Model, Task, MODELS, QUANTS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fit {
    /// Entire model + context fits in VRAM: fast.
    Gpu,
    /// Part of the layers on GPU, rest in RAM: usable but slower.
    Partial,
    /// Runs entirely on CPU from system RAM: slow.
    Cpu,
}


pub struct Rec {
    pub model: &'static Model,
    pub quant: &'static str,
    pub size_gb: f64,
    pub fit: Fit,
}

impl Rec {
    /// 1-5 stars: rough model quality (by effective size) minus a penalty for slow fits.
    pub fn rating(&self) -> u8 {
        // Geometric mean of total and active params: MoE models sit between the two.
        let eff = (self.model.params_b * self.model.active_b).sqrt();
        let quality: i32 = match eff {
            e if e <= 1.5 => 1,
            e if e <= 4.5 => 2,
            e if e <= 9.0 => 3,
            e if e <= 15.0 => 4,
            _ => 5,
        };
        let penalty = match self.fit {
            Fit::Gpu => 0,
            Fit::Partial | Fit::Cpu => 1,
        };
        (quality - penalty).clamp(1, 5) as u8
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

pub fn recommend(b: &Budget, task: Option<Task>) -> Vec<Rec> {
    // Leave headroom for Windows and the GPU's own display use.
    let vram = (b.vram_gb - 0.5).max(0.0);
    let ram = (b.ram_gb - 4.0).max(0.0);

    let mut out = Vec::new();
    for model in MODELS {
        if let Some(t) = task {
            if model.task != t {
                continue;
            }
        }
        let oh = overhead_gb(model.params_b);

        let mut pick: Option<Rec> = None;
        for (q, per_b) in QUANTS {
            let size = model.params_b * per_b;
            if size + oh <= vram {
                pick = Some(Rec { model, quant: q, size_gb: size, fit: Fit::Gpu });
                break;
            }
        }
        if pick.is_none() {
            let (q, per_b) = QUANTS[QUANTS.len() - 1];
            let size = model.params_b * per_b;
            let total = size + oh;
            if vram >= 2.0 && total <= vram + ram {
                pick = Some(Rec { model, quant: q, size_gb: size, fit: Fit::Partial });
            } else if total <= ram {
                pick = Some(Rec { model, quant: q, size_gb: size, fit: Fit::Cpu });
            }
        }
        if let Some(r) = pick {
            // Partial/CPU only makes sense when per-token compute is small.
            let usable = match r.fit {
                Fit::Gpu => true,
                Fit::Partial => model.active_b <= 35.0,
                Fit::Cpu => model.active_b <= 15.0,
            };
            if usable {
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
