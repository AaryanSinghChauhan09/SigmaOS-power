//! Power profiles — named power/performance policies lowered to sysfs writes
//! and service commands through the [`crate::runner::Runner`] abstraction.

use crate::plan::Action;
use crate::sysfs;
use serde::Serialize;
use std::path::Path;

/// A named power profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Profile {
    /// Profile id: `power-saver`, `balanced`, `performance`.
    pub id: &'static str,
    /// Human description.
    pub description: &'static str,
    /// CPU governor to request.
    pub governor: &'static str,
    /// platform_profile value (ACPI), if the platform exposes one.
    pub platform_profile: Option<&'static str>,
}

/// Built-in profiles (upstream `powerprofilesctl` names).
pub const PROFILES: &[Profile] = &[
    Profile {
        id: "power-saver",
        description: "Maximise battery life: powersave governor, platform power-saver mode",
        governor: "powersave",
        platform_profile: Some("low-power"),
    },
    Profile {
        id: "balanced",
        description: "Balanced power/performance: schedutil governor, platform balanced mode",
        governor: "schedutil",
        platform_profile: Some("balanced"),
    },
    Profile {
        id: "performance",
        description: "Maximise performance: performance governor, platform performance mode",
        governor: "performance",
        platform_profile: Some("performance"),
    },
];

/// Look up a profile by id.
pub fn find(id: &str) -> Option<&'static Profile> {
    PROFILES.iter().find(|p| p.id == id)
}

/// Detect the active profile heuristically from live governor + platform
/// values (exact state tracking lives in a state file written by `set`).
pub fn detect_active(root: &Path) -> Option<&'static str> {
    let gov = sysfs::cpu_governor(root).unwrap_or_default();
    let plat = sysfs::platform_profile(root).unwrap_or_default();
    match (gov.as_str(), plat.as_str()) {
        ("powersave", "low-power") | ("powersave", _) => Some("power-saver"),
        ("performance", "performance") | ("performance", _) => Some("performance"),
        ("schedutil", _) | ("ondemand", _) | ("conservative", _) => Some("balanced"),
        _ => None,
    }
}

/// Plan actions needed to activate `profile` under `root`.
///
/// Governor writes target every present `scaling_governor` file; the platform
/// profile write is emitted only when the sysfs knob exists (checked via
/// `runner.exists` so plans stay honest on real hardware).
pub fn plan_set(root: &Path, profile: &Profile) -> Vec<Action> {
    let mut actions = Vec::new();
    // CPU governors: enumerate cpu dirs and emit a write per governor file.
    let cpu_base = root.join("sys/devices/system/cpu");
    let mut cpu_dirs: Vec<_> = std::fs::read_dir(&cpu_base)
        .map(|it| it.flatten().collect())
        .unwrap_or_default();
    cpu_dirs.sort_by_key(|e| e.file_name());
    for entry in cpu_dirs {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("cpu") || name.contains('-') {
            continue;
        }
        let gov_path = entry.path().join("cpufreq/scaling_governor");
        if gov_path.exists() {
            actions.push(Action::WriteFile {
                path: gov_path.to_string_lossy().to_string(),
                content: format!("{}\n", profile.governor),
                mode: None,
                owner: None,
            });
        }
    }
    // Platform profile knob (ACPI), only when present.
    if let Some(pp) = profile.platform_profile {
        let pp_path = root.join("sys/firmware/acpi/platform_profile");
        if pp_path.exists() {
            actions.push(Action::WriteFile {
                path: pp_path.to_string_lossy().to_string(),
                content: format!("{pp}\n"),
                mode: None,
                owner: None,
            });
        }
    }
    // Persist the choice for detect/CLI consumers.
    actions.push(Action::WriteFile {
        path: root
            .join("etc/sigmaos/power-profile")
            .to_string_lossy()
            .to_string(),
        content: format!("{}\n", profile.id),
        mode: Some("0644".into()),
        owner: None,
    });
    actions
}
