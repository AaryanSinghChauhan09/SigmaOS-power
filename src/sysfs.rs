//! sysfs power_supply collectors — fixture-root reads for testability.

use std::path::Path;

/// One power supply (battery or AC adapter).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Supply {
    /// sysfs directory name (e.g. `BAT0`, `ADP1`).
    pub name: String,
    /// `type` file value: `Battery`, `Mains`, `USB`, ...
    pub supply_type: String,
    /// `status` for batteries: `Charging`, `Discharging`, `Full`, ...
    pub status: Option<String>,
    /// `capacity` percent (0–100).
    pub capacity_pct: Option<u8>,
    /// `model_name`.
    pub model: Option<String>,
    /// `online` for mains supplies.
    pub online: Option<bool>,
    /// `energy_now`/`energy_full` µWh when present.
    pub energy_now_uj: Option<u64>,
    /// `energy_full` µWh.
    pub energy_full_uj: Option<u64>,
    /// `time_to_empty_now` minutes when present.
    pub time_to_empty_min: Option<u64>,
    /// `status` of charge cycle count.
    pub cycle_count: Option<u64>,
}

impl Supply {
    /// Whether this is a battery.
    pub fn is_battery(&self) -> bool {
        self.supply_type.eq_ignore_ascii_case("battery")
    }
    /// Whether this is a mains/AC supply.
    pub fn is_mains(&self) -> bool {
        matches!(
            self.supply_type.to_ascii_lowercase().as_str(),
            "mains" | "usb"
        )
    }
}

fn read_trim(root: &Path, rel: &str) -> Option<String> {
    std::fs::read_to_string(root.join(rel))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn read_num(root: &Path, rel: &str) -> Option<u64> {
    read_trim(root, rel)?.parse().ok()
}

/// Enumerate supplies under `<root>/sys/class/power_supply/`.
pub fn enumerate(root: &Path) -> Vec<Supply> {
    let base = root.join("sys/class/power_supply");
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(&base) else {
        return out;
    };
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let supply = Supply {
            name: name.clone(),
            supply_type: read_trim(&dir, "type").unwrap_or_default(),
            status: read_trim(&dir, "status"),
            capacity_pct: read_num(&dir, "capacity").map(|v| v.min(100) as u8),
            model: read_trim(&dir, "model_name"),
            online: read_trim(&dir, "online").and_then(|s| match s.as_str() {
                "1" => Some(true),
                "0" => Some(false),
                _ => None,
            }),
            energy_now_uj: read_num(&dir, "energy_now"),
            energy_full_uj: read_num(&dir, "energy_full"),
            time_to_empty_min: read_num(&dir, "time_to_empty_now"),
            cycle_count: read_num(&dir, "cycle_count"),
        };
        out.push(supply);
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Aggregate power status across supplies.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PowerStatus {
    /// All discovered supplies.
    pub supplies: Vec<Supply>,
    /// Primary battery (first `Battery` type), if any.
    pub battery: Option<Supply>,
    /// Whether any mains supply reports online.
    pub ac_online: bool,
    /// Effective power source: `battery`, `ac`, or `unknown`.
    pub source: &'static str,
}

/// Build [`PowerStatus`] from enumerated supplies.
pub fn status(root: &Path) -> PowerStatus {
    let supplies = enumerate(root);
    let battery = supplies.iter().find(|s| s.is_battery()).cloned();
    let ac_online = supplies
        .iter()
        .any(|s| s.is_mains() && s.online == Some(true));
    let source = if ac_online {
        "ac"
    } else if battery.is_some() {
        "battery"
    } else {
        "unknown"
    };
    PowerStatus {
        supplies,
        battery,
        ac_online,
        source,
    }
}

/// Current CPU scaling governor (first online cpu's sysfs value).
pub fn cpu_governor(root: &Path) -> Option<String> {
    let base = root.join("sys/devices/system/cpu");
    let mut entries: Vec<_> = std::fs::read_dir(&base).ok()?.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("cpu") || name == "cpufreq" || name.contains('-') {
            continue;
        }
        if let Some(g) = read_trim(&entry.path(), "cpufreq/scaling_governor") {
            return Some(g);
        }
    }
    None
}

/// Current platform profile (`/sys/firmware/acpi/platform_profile`).
pub fn platform_profile(root: &Path) -> Option<String> {
    read_trim(root, "sys/firmware/acpi/platform_profile")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!("pwr-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("sys/class/power_supply/BAT0")).unwrap();
        std::fs::create_dir_all(base.join("sys/class/power_supply/ADP1")).unwrap();
        base
    }

    fn write(root: &Path, supply: &str, file: &str, val: &str) {
        std::fs::write(
            root.join("sys/class/power_supply").join(supply).join(file),
            val,
        )
        .unwrap();
    }

    #[test]
    fn enumerate_battery_and_mains() {
        // Arrange
        let d = fixture("enum");
        write(&d, "BAT0", "type", "Battery\n");
        write(&d, "BAT0", "status", "Discharging\n");
        write(&d, "BAT0", "capacity", "87\n");
        write(&d, "BAT0", "energy_now", "30000000\n");
        write(&d, "BAT0", "energy_full", "50000000\n");
        write(&d, "BAT0", "cycle_count", "120\n");
        write(&d, "ADP1", "type", "Mains\n");
        write(&d, "ADP1", "online", "0\n");
        // Act
        let supplies = enumerate(&d);
        // Assert
        assert_eq!(supplies.len(), 2);
        let bat = supplies.iter().find(|s| s.name == "BAT0").unwrap();
        assert!(bat.is_battery());
        assert_eq!(bat.capacity_pct, Some(87));
        assert_eq!(bat.energy_now_uj, Some(30000000));
        assert_eq!(bat.cycle_count, Some(120));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn status_prefers_ac_when_online() {
        // Arrange
        let d = fixture("ac");
        write(&d, "BAT0", "type", "Battery\n");
        write(&d, "ADP1", "type", "Mains\n");
        write(&d, "ADP1", "online", "1\n");
        // Act
        let st = status(&d);
        // Assert
        assert!(st.ac_online);
        assert_eq!(st.source, "ac");
        assert!(st.battery.is_some());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn status_battery_when_ac_offline() {
        // Arrange
        let d = fixture("bat");
        write(&d, "BAT0", "type", "Battery\n");
        write(&d, "ADP1", "type", "Mains\n");
        write(&d, "ADP1", "online", "0\n");
        // Act
        let st = status(&d);
        // Assert
        assert!(!st.ac_online);
        assert_eq!(st.source, "battery");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cpu_governor_reads_first_cpu() {
        // Arrange
        let d = fixture("gov");
        let cpu = d.join("sys/devices/system/cpu/cpu0/cpufreq");
        std::fs::create_dir_all(&cpu).unwrap();
        std::fs::write(cpu.join("scaling_governor"), "powersave\n").unwrap();
        // Act + Assert
        assert_eq!(cpu_governor(&d).as_deref(), Some("powersave"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn empty_tree_yields_empty_status() {
        // Arrange
        let d = std::env::temp_dir().join(format!("pwr-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // Act
        let st = status(&d);
        // Assert
        assert!(st.supplies.is_empty());
        assert_eq!(st.source, "unknown");
        let _ = std::fs::remove_dir_all(&d);
    }
}
