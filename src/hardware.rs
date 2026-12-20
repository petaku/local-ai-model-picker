use sysinfo::System;

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

#[derive(Debug, Clone)]
pub struct Gpu {
    pub name: String,
    /// Dedicated video memory in GiB.
    pub vram_gb: f64,
}

#[derive(Debug, Clone)]
pub struct Hardware {
    pub cpu_name: String,
    pub cpu_threads: usize,
    pub ram_total_gb: f64,
    pub gpus: Vec<Gpu>,
}

impl Hardware {
    /// The GPU with the most dedicated memory (used for model sizing).
    pub fn best_gpu(&self) -> Option<&Gpu> {
        self.gpus
            .iter()
            .max_by(|a, b| a.vram_gb.partial_cmp(&b.vram_gb).unwrap())
    }
}

pub fn detect() -> Hardware {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu();

    let cpu_name = sys
        .cpus()
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_else(|| "Unknown CPU".into());

    Hardware {
        cpu_name,
        cpu_threads: sys.cpus().len(),
        ram_total_gb: sys.total_memory() as f64 / GIB,
        gpus: detect_gpus(),
    }
}

#[cfg(windows)]
fn detect_gpus() -> Vec<Gpu> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};

    let mut out = Vec::new();
    let factory: IDXGIFactory1 = match unsafe { CreateDXGIFactory1() } {
        Ok(f) => f,
        Err(_) => return out,
    };

    let mut i = 0;
    while let Ok(adapter) = unsafe { factory.EnumAdapters1(i) } {
        i += 1;
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else {
            continue;
        };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue; // skip "Microsoft Basic Render Driver"
        }
        let len = desc.Description.iter().position(|&c| c == 0).unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..len]);
        let vram_gb = desc.DedicatedVideoMemory as f64 / GIB;
        // Windows can list the same adapter more than once; show it once.
        if out.iter().any(|g: &Gpu| g.name == name && (g.vram_gb - vram_gb).abs() < 0.05) {
            continue;
        }
        out.push(Gpu {
            name,
            vram_gb,
        });
    }
    out
}

#[cfg(not(windows))]
fn detect_gpus() -> Vec<Gpu> {
    Vec::new()
}
