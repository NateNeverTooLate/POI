use serde::{Deserialize, Serialize};

pub(crate) use crate::platform::detect;
pub(crate) use detect as for_diagnostics;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AdditionalAdapter {
    pub gpu: String,
    pub vram_bytes: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub driver_version: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub gpu: Option<String>,
    pub arch: String,
    pub vendor_id: Option<u32>,
    pub vram_bytes: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_height: Option<u32>,
    pub logical_cores: usize,
    pub os: String,
    pub driver: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub driver_version: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) additional_adapters: Vec<AdditionalAdapter>,
}

/// The display size that Ultrawide fills when Resolution is Auto. Without a
/// requested size the game reads the primary display itself, accepting the
/// range of `auto_res` in larp-ultrawide's options.rs.
pub(crate) fn ultrawide_display(ultrawide: bool, display: Option<(u32, u32)>) -> Option<(u32, u32)> {
    display.filter(|(width, height)| {
        ultrawide && (640..=7680).contains(width) && (360..=4320).contains(height)
    })
}

/// The output size of an Auto resolution, matching outputSize in controls.ts.
pub(crate) fn auto_output(console: &str, ultrawide: bool, display: Option<(u32, u32)>) -> String {
    match ultrawide_display(ultrawide, display) {
        Some((width, height)) => format!("{width}x{height}"),
        None => default_resolution(console, display).into(),
    }
}

// Keep the ordering policy in sync with outputSize in controls.ts.
pub(crate) fn default_resolution(console: &str, display: Option<(u32, u32)>) -> &'static str {
    let x = console == "series-x";
    let Some((width, height)) = display else {
        return if x { "3840x2160" } else { "1920x1080" };
    };
    let cap = if x { 3840 * 2400 } else { 2560 * 1440 };
    crate::settings::SETTINGS
        .iter()
        .find(|def| def.key == "resolution")
        .unwrap()
        .choices
        .iter()
        .filter_map(|choice| {
            let (w, h) = choice.text.split_once('x')?;
            let (w, h) = (w.parse::<u32>().ok()?, h.parse::<u32>().ok()?);
            let same_aspect = u64::from(w) * u64::from(height) == u64::from(h) * u64::from(width);
            (w <= width && h <= height && w * h <= cap).then_some(((same_aspect, w * h), choice.text))
        })
        .max_by_key(|&(rank, _)| rank)
        .map_or("1280x720", |(_, size)| size)
}

#[test]
fn auto_resolution_respects_display_aspect_and_console_budget() {
    for (display, s, x) in [
        (None, "1920x1080", "3840x2160"),
        (Some((3840, 2400)), "1920x1200", "3840x2400"),
        (Some((3840, 2160)), "2560x1440", "3840x2160"),
        (Some((3440, 1440)), "2560x1440", "3440x1440"),
        (Some((2880, 1800)), "1920x1200", "2560x1600"),
        (Some((1366, 768)), "1280x720", "1280x720"),
        (Some((1024, 600)), "1280x720", "1280x720"),
    ] {
        assert_eq!(default_resolution("series-s", display), s);
        assert_eq!(default_resolution("series-x", display), x);
        assert_eq!(auto_output("series-s", false, display), s);
        assert_eq!(auto_output("series-x", false, display), x);
    }
}

#[test]
fn auto_ultrawide_output_is_the_display_size() {
    for console in ["series-s", "series-x"] {
        for (w, h) in [(3840, 1600), (5120, 2160), (5120, 1440), (3440, 1440), (2560, 1080), (1920, 1080)] {
            assert_eq!(auto_output(console, true, Some((w, h))), format!("{w}x{h}"));
        }
        // The game leaves these to the standard choice as well.
        for display in [None, Some((7681, 2160)), Some((5120, 4321)), Some((639, 360)), Some((640, 359))] {
            assert_eq!(auto_output(console, true, display), default_resolution(console, display));
        }
    }
    for (display, s, x) in [
        ((3840, 1600), "2560x1440", "3440x1440"),
        ((5120, 2160), "2560x1440", "3840x2160"),
        ((2560, 1080), "1920x1080", "1920x1080"),
    ] {
        assert_eq!(auto_output("series-s", false, Some(display)), s);
        assert_eq!(auto_output("series-x", false, Some(display)), x);
    }
}

pub(crate) fn architecture(name: Option<&str>) -> String {
    adapter_family(name.unwrap_or_default()).into()
}

// Keep this classifier in sync with larp-gpu's overlay/advisor.rs.
fn adapter_family(adapter: &str) -> &'static str {
    let lower = adapter.trim_end_matches('\0').to_ascii_lowercase();
    // Workstation model numbers overlap multiple GeForce generations.
    if lower.contains("rtx") {
        for word in lower.split_ascii_whitespace() {
            match word {
                "blackwell" => return "blackwell",
                "ada" => return "ada",
                "quadro" => return "turing",
                _ => {}
            }
        }
    }
    // Radeon VII, RX Vega and the older GCN cards (R5/R7/R9/HD) have no mesh shaders.
    if lower.contains("vega")
        || lower.contains("radeon vii")
        || lower.contains("radeon r5")
        || lower.contains("radeon r7")
        || lower.contains("radeon r9")
        || lower.contains("radeon hd")
    {
        return "gcn";
    }
    if let Some((_, suffix)) = lower.split_once("rx") {
        let model = suffix.trim_start().as_bytes();
        // RX 400/500 (Polaris, e.g. RX 580): three digits, 4xx or 5xx.
        if model.iter().take_while(|b| b.is_ascii_digit()).count() == 3
            && matches!(model[0], b'4' | b'5')
        {
            return "polaris";
        }
        if model.iter().take_while(|b| b.is_ascii_digit()).count() == 4 {
            return match model[0] {
                b'5' => "rdna1",
                b'6' => "rdna2",
                b'7' => "rdna3",
                b'9' => "rdna4",
                _ => "unknown",
            };
        }
    }
    let name = lower.replace(' ', "");
    for (model, arch) in [
        ("titanrtx", "turing"),
        ("rtxa", "ampere"),
        ("rtx2050", "ampere"),
        ("rtx20", "turing"),
        ("gtx16", "turing"),
        // Cards without mesh shaders, which the engine needs to draw the world:
        // GTX 10-series (Pascal) and everything older.
        ("gtx10", "pascal"),
        ("gt10", "pascal"),
        ("titanxp", "pascal"),
        ("titanx(pascal)", "pascal"),
        ("quadrop", "pascal"),
        ("gtx9", "maxwell"),
        ("gtx7", "maxwell"),
        ("gtx6", "maxwell"),
        ("gtx5", "maxwell"),
        ("gtx4", "maxwell"),
        ("gt7", "maxwell"),
        ("gt6", "maxwell"),
        ("gt5", "maxwell"),
        ("gt4", "maxwell"),
        ("titanx", "maxwell"),
        ("quadrom", "maxwell"),
        ("quadrok", "maxwell"),
        ("quadrogp", "pascal"),
        ("quadrogv", "maxwell"),
        ("quadrot", "turing"),
        // GeForce MX laptop chips: MX4xx is Turing, everything before it is Pascal or older.
        ("geforcemx4", "turing"),
        ("geforcemx", "pascal"),
        // AMD workstation and older APU graphics.
        ("prow5", "rdna1"),
        ("prow6", "rdna2"),
        ("prow7", "rdna3"),
        ("prow9", "rdna4"),
        ("aipror9", "rdna4"),
        ("prowx", "polaris"),
        ("(tm)r5", "gcn"),
        ("(tm)r7", "gcn"),
        ("(tm)r9", "gcn"),
        ("(tm)hd", "gcn"),
        // Intel integrated graphics (no mesh shaders).
        ("intel(r)uhd", "intelgfx"),
        ("intel(r)hd", "intelgfx"),
        ("intel(r)iris", "intelgfx"),
        ("inteluhd", "intelgfx"),
        ("intelhd", "intelgfx"),
        ("inteliris", "intelgfx"),
        ("intel(r)graphics", "intelgfx"),
        ("intel(r)xe", "intelgfx"),
        ("intelgraphics", "intelgfx"),
        ("intelxe", "intelgfx"),
        // No real graphics card: virtual machines, remote sessions and Windows' software renderer.
        ("microsoftbasic", "software"),
        ("basicrenderdriver", "software"),
        ("basicdisplay", "software"),
        ("vmwaresvga", "software"),
        ("virtualbox", "software"),
        ("hyper-v", "software"),
        ("parsecvirtual", "software"),
        ("remotedisplay", "software"),
        ("rtx30", "ampere"),
        ("rtx40", "ada"),
        ("rtx50", "blackwell"),
        ("intel(r)arc", "arc"),
        ("intelarc", "arc"),
    ] {
        if name.contains(model) {
            return arch;
        }
    }
    "unknown"
}


/// What the graphics driver itself says about the card (Direct3D 12). A field is
/// `None` when the question could not be asked, never when the answer is "no".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GpuCaps {
    pub(crate) device: bool,
    pub(crate) mesh_shaders: Option<bool>,
}

/// Why this graphics card cannot run the game, or `None` when it can (or when
/// the card is not recognised, in which case the launch is allowed). The
/// engine draws almost everything with mesh shaders, so cards without them
/// start but show an empty world, and several also lack required Direct3D 12
/// features. Set `POI_ALLOW_UNSUPPORTED=1` to launch anyway.
pub(crate) fn gpu_unsupported_reason(hardware: &Hardware) -> Option<String> {
    if std::env::var_os("POI_ALLOW_UNSUPPORTED").is_some() {
        return None;
    }
    let gpu = hardware.gpu.as_deref().unwrap_or("This graphics card");
    let why = match hardware.arch.as_str() {
        "polaris" => "AMD RX 400 and RX 500 cards (Polaris) have no mesh shaders, enhanced barriers or Shader Model 6.6",
        "gcn" => "AMD Radeon VII, RX Vega and older Radeon cards have no mesh shaders",
        "rdna1" => "AMD RX 5000 cards (RDNA 1) have no mesh shaders",
        "pascal" => "NVIDIA GTX 10-series cards have no mesh shaders",
        "maxwell" => "NVIDIA GTX 900-series and older cards have no mesh shaders",
        "intelgfx" => "Intel UHD, HD and Iris graphics do not support the required Direct3D 12 features",
        "software" => "No real graphics card is visible (this looks like a virtual machine, a remote session or a software display)",
        _ => "",
    };
    if !why.is_empty() {
        return Some(format!(
            "{gpu} cannot run this game: {why}. The game would start with most of the world missing, or not start at all. Supported cards are NVIDIA RTX 20-series or newer and AMD RX 6000 or newer."
        ));
    }
    if let Some(vram) = hardware.vram_bytes
        && vram > 0
        && vram < 4 * 1024 * 1024 * 1024
    {
        return Some(format!(
            "{gpu} has less than 4 GB of video memory. The game needs at least 8 GB (6 GB may work with reduced settings)."
        ));
    }
    // The name did not settle it: ask the driver. Only a clear "no mesh shaders" blocks the
    // launch. A device that cannot be made, or a question that cannot be asked, never does,
    // so a slow or odd driver cannot lock a working PC out.
    let caps = crate::platform::gpu_caps()?;
    if caps.device && caps.mesh_shaders == Some(false) {
        let recent_family = ["turing", "ampere", "ada", "blackwell", "rdna2", "rdna3", "rdna4", "arc"]
            .contains(&hardware.arch.as_str());
        return Some(if recent_family {
            format!(
                "{gpu} is a card that should support mesh shaders, but its graphics driver says it does not. The driver is probably out of date or broken: install the newest driver from NVIDIA, AMD or Intel (a clean install helps), restart, and try again."
            )
        } else {
            format!(
                "{gpu} reports no mesh shader support, which the game needs. Supported cards are NVIDIA RTX 20-series or newer and AMD RX 6000 or newer."
            )
        });
    }
    None
}

/// Why this PC's processor or memory cannot run the game, or `None`.
pub(crate) fn pc_unsupported_reason() -> Option<String> {
    if std::env::var_os("POI_ALLOW_UNSUPPORTED").is_some() {
        return None;
    }
    #[cfg(target_arch = "x86_64")]
    {
        if !(std::arch::is_x86_feature_detected!("avx2")
            && std::arch::is_x86_feature_detected!("bmi2")
            && std::arch::is_x86_feature_detected!("fma")
            && std::arch::is_x86_feature_detected!("lzcnt"))
        {
            return Some(
                "This processor does not support AVX2 (and BMI2, FMA, LZCNT). The game needs an Intel Core 4th generation (Haswell, 2013) or newer, or an AMD Ryzen. Some Pentium and Celeron models lack AVX2."
                    .to_owned(),
            );
        }
    }
    match total_memory() {
        Some(bytes) if bytes < 7 * 1024 * 1024 * 1024 => Some(
            "This PC has less than 8 GB of memory. The game needs at least 16 GB (32 GB recommended)."
                .to_owned(),
        ),
        _ => None,
    }
}

/// Total and currently free physical memory, in bytes.
pub(crate) fn memory_bytes() -> Option<(u64, u64)> {
    #[cfg(windows)]
    {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut status = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        // SAFETY: `status` is a valid, correctly sized MEMORYSTATUSEX.
        unsafe { GlobalMemoryStatusEx(&mut status).ok()? };
        Some((status.ullTotalPhys, status.ullAvailPhys))
    }
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let field = |name: &str| -> Option<u64> {
            let line = text.lines().find(|l| l.starts_with(name))?;
            line.split_whitespace().nth(1)?.parse::<u64>().ok().map(|kb| kb * 1024)
        };
        Some((field("MemTotal:")?, field("MemAvailable:")?))
    }
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        None
    }
}

fn total_memory() -> Option<u64> {
    memory_bytes().map(|(total, _)| total)
}

/// How well this PC's parts fit together for the game. Each entry is one plain sentence,
/// so the PC Setup page can show what to change. Empty means nothing stands out.
pub(crate) fn balance_notes(hardware: &Hardware) -> Vec<String> {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let mut notes = Vec::new();
    if let Some((total, free)) = memory_bytes() {
        let total_gib = total as f64 / GIB;
        let free_gib = free as f64 / GIB;
        if total_gib < 15.0 {
            notes.push(format!(
                "This PC has {total_gib:.0} GB of memory. The game runs best with 16 GB or more and can stutter or crash with less."
            ));
        }
        if free_gib < 4.0 {
            notes.push(format!(
                "Only {free_gib:.1} GB of memory is free right now. Close browsers, launchers and overlays before you play."
            ));
        }
    }
    if let Ok(threads) = std::thread::available_parallelism()
        && threads.get() < 6
    {
        notes.push(format!(
            "The processor has {} threads. Six cores (12 threads) or more are recommended, and fewer can make driving stutter.",
            threads.get()
        ));
    }
    if let Some(vram) = hardware.vram_bytes
        && vram > 0
        && (vram as f64) < 7.5 * GIB
        && !notes.iter().any(|n| n.contains("video memory"))
    {
        notes.push(format!(
            "The graphics card has {:.0} GB of video memory. 8 GB or more is recommended; lower texture detail helps.",
            vram as f64 / GIB
        ));
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hardware_json_round_trips_with_and_without_driver_version() {
        let mut json = serde_json::json!({
            "gpu": "RTX 3070", "arch": "ampere", "vendorId": 0x10de,
            "vramBytes": 8589934592u64, "logicalCores": 8, "os": "Windows",
            "driver": "572.42",
        });
        let old: Hardware = serde_json::from_value(json.clone()).unwrap();
        assert!(old.driver_version.is_none());
        assert_eq!(serde_json::to_value(old).unwrap(), json);

        json["driverVersion"] = "32.0.15.7242 (NVIDIA 572.42)".into();
        json["additionalAdapters"] = serde_json::json!([
            {"gpu": "Intel Arc", "vramBytes": 0, "driverVersion": "32.0.101.6559"},
            {"gpu": "Other", "vramBytes": 1024},
        ]);
        let current: Hardware = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(current).unwrap(), json);
    }

    #[test]
    fn adapter_names_identify_only_known_families() {
        for (name, arch) in [
            ("GeForce RTX 2080 Ti", "turing"),
            ("card0 NVIDIA GeForce RTX 3070 Laptop GPU", "ampere"),
            ("rtx4060ti", "ada"),
            ("NVIDIA GeForce RTX 5090 D", "blackwell"),
            ("AMD Radeon RX 6700 XT", "rdna2"),
            ("Radeon RX 7900XTX", "rdna3"),
            ("RX 9070 XT", "rdna4"),
            ("Intel(R) Arc(TM) A770 Graphics", "arc"),
            ("Intel Arc B580", "arc"),
            ("Intel UHD Graphics", "intelgfx"),
            ("Intel(R) Iris(R) Xe Graphics", "intelgfx"),
            ("AMD Radeon RX 5700 XT", "rdna1"),
            ("AMD Radeon RX Vega 64", "gcn"),
            ("AMD Radeon VII", "gcn"),
            ("NVIDIA GeForce GTX 980 Ti", "maxwell"),
            ("NVIDIA GeForce MX450", "turing"),
            ("NVIDIA GeForce MX150", "pascal"),
            ("NVIDIA Quadro T1000", "turing"),
            ("NVIDIA Quadro P2000", "pascal"),
            ("NVIDIA RTX A2000", "ampere"),
            ("AMD Radeon PRO W6800", "rdna2"),
            ("AMD Radeon PRO WX 7100", "polaris"),
            ("AMD Radeon(TM) R7 Graphics", "gcn"),
            ("AMD Radeon RX 7600M XT", "rdna3"),
            ("Intel(R) Graphics", "intelgfx"),
            ("Intel(R) Arc(TM) A750 Graphics", "arc"),
            ("Microsoft Basic Render Driver", "software"),
            ("VMware SVGA 3D", "software"),
            ("AMD Radeon(TM) Graphics", "unknown"),
            ("GeForce GTX 1660 SUPER", "turing"),
            ("NVIDIA GeForce GTX 1080 Ti", "pascal"),
            ("GeForce GTX 1060 6GB", "pascal"),
            ("GeForce GTX 1650", "turing"),
            ("NVIDIA TITAN RTX", "turing"),
            ("Quadro RTX 5000", "turing"),
            ("RTX 2050", "ampere"),
            ("RTX A4000", "ampere"),
            ("RTX A5000", "ampere"),
            ("RTX A6000", "ampere"),
            ("RTX 2000 Ada", "ada"),
            ("NVIDIA RTX 5000 Ada Generation", "ada"),
            (
                "NVIDIA RTX PRO 6000 Blackwell Workstation Edition",
                "blackwell",
            ),
            ("AMD Radeon RX 640", "unknown"),
            ("Radeon RX 640 4GB", "unknown"),
            ("Radeon RX 790", "unknown"),
            ("Radeon RX7900XTX", "rdna3"),
            ("AMD Radeon RX 67000", "unknown"),
            ("AMD Radeon RX 580", "polaris"),
            ("Microsoft Basic Display Adapter", "software"),
        ] {
            assert_eq!(architecture(Some(name)), arch, "{name}");
        }
        assert_eq!(architecture(None), "unknown");
    }

    #[test]
    fn neural_rendering_receives_the_adapter_name_and_pci_vendor_even_without_a_driver_version() {
        for (name, vendor) in [
            (Some("NVIDIA GeForce RTX 2060"), Some(0x10de)),
            (Some("NVIDIA GeForce RTX 3070 Laptop GPU"), Some(0x10de)),
            (Some("NVIDIA GeForce RTX 4090 D"), Some(0x10de)),
            (Some("NVIDIA GeForce RTX 5070 Ti"), Some(0x10de)),
            (Some("NVIDIA GeForce GTX 1660"), Some(0x10de)),
            (Some("AMD Radeon RX 7900 XTX"), Some(0x1002)),
            (None, None),
        ] {
            let hardware = Hardware {
                arch: architecture(name),
                gpu: name.map(str::to_owned),
                vendor_id: vendor,
                vram_bytes: None,
                display_width: None,
                display_height: None,
                logical_cores: 8,
                os: "Windows".into(),
                driver: None,
                driver_version: None,
                additional_adapters: vec![],
            };
            let json = serde_json::to_value(hardware).unwrap();
            assert_eq!(json["gpu"].as_str(), name);
            assert_eq!(json["arch"], architecture(name));
            assert_eq!(json["vendorId"].as_u64(), vendor.map(u64::from));
        }
    }
}
