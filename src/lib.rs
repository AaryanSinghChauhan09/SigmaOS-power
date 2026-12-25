//! SigmaOS-power — power management: battery/sysfs monitoring, power profiles,
//! and sleep/suspend actions.
//!
//! Inspired by `power-profiles-daemon`, `upower`, and `systemd-logind` sleep
//! verbs. All hardware reads go through a fixture-friendly root; all side
//! effects go through [`runner::Runner`].

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod plan;
pub mod profiles;
pub mod runner;
pub mod sysfs;

pub use plan::{sleep_command, Action, SleepTarget};
pub use profiles::{detect_active, find as find_profile, plan_set, Profile, PROFILES};
pub use runner::{apply_action, FakeRunner, Runner, RunnerError, SysRunner};
pub use sysfs::{cpu_governor, enumerate, platform_profile, status, PowerStatus, Supply};

use serde::Serialize;
use std::path::PathBuf;

/// Top-level power manager.
pub struct PowerManager<'a> {
    runner: &'a mut dyn Runner,
    /// Filesystem root for sysfs-style reads (`/` live, fixture dir in tests).
    pub root: PathBuf,
}

impl<'a> PowerManager<'a> {
    /// New manager.
    pub fn new(runner: &'a mut dyn Runner, root: PathBuf) -> Self {
        Self { runner, root }
    }

    /// Live-system manager.
    pub fn live(runner: &'a mut dyn Runner) -> Self {
        Self::new(runner, PathBuf::from("/"))
    }

    /// Current power status (supplies + source).
    pub fn status(&self) -> PowerStatus {
        sysfs::status(&self.root)
    }

    /// Detected active profile id.
    pub fn active_profile(&self) -> Option<&'static str> {
        profiles::detect_active(&self.root)
    }

    /// Plan profile activation (no execution).
    pub fn plan_profile(&self, id: &str) -> Result<Vec<Action>, PowerError> {
        let p = find_profile(id).ok_or(PowerError::UnknownProfile(id.to_string()))?;
        Ok(plan_set(&self.root, p))
    }

    /// Apply profile activation.
    pub fn set_profile(&mut self, id: &str) -> Result<Vec<Action>, PowerError> {
        let actions = self.plan_profile(id)?;
        for a in &actions {
            apply_action(self.runner, a).map_err(|e| PowerError::Apply(e.to_string()))?;
        }
        Ok(actions)
    }

    /// Plan a sleep action.
    pub fn plan_sleep(&self, target: SleepTarget) -> Vec<Action> {
        vec![Action::Run {
            argv: sleep_command(target),
        }]
    }

    /// Execute a sleep action (dangerous — actually suspends/powers off).
    pub fn sleep(&mut self, target: SleepTarget) -> Result<(), PowerError> {
        for a in self.plan_sleep(target) {
            apply_action(self.runner, &a).map_err(|e| PowerError::Apply(e.to_string()))?;
        }
        Ok(())
    }
}

/// Serializable status snapshot for `--json`.
#[derive(Debug, Clone, Serialize)]
pub struct StatusReport {
    /// Effective source.
    pub source: &'static str,
    /// AC online.
    pub ac_online: bool,
    /// Active profile id (heuristic).
    pub profile: Option<&'static str>,
    /// CPU governor.
    pub cpu_governor: Option<String>,
    /// Platform profile.
    pub platform_profile: Option<String>,
    /// Supplies.
    pub supplies: Vec<SupplyReport>,
}

/// Serializable supply.
#[derive(Debug, Clone, Serialize)]
pub struct SupplyReport {
    /// name.
    pub name: String,
    /// type.
    pub supply_type: String,
    /// battery status.
    pub status: Option<String>,
    /// capacity %.
    pub capacity_pct: Option<u8>,
    /// model.
    pub model: Option<String>,
    /// online (mains).
    pub online: Option<bool>,
    /// cycle count.
    pub cycle_count: Option<u64>,
    /// minutes to empty.
    pub time_to_empty_min: Option<u64>,
}

impl From<&Supply> for SupplyReport {
    fn from(s: &Supply) -> Self {
        Self {
            name: s.name.clone(),
            supply_type: s.supply_type.clone(),
            status: s.status.clone(),
            capacity_pct: s.capacity_pct,
            model: s.model.clone(),
            online: s.online,
            cycle_count: s.cycle_count,
            time_to_empty_min: s.time_to_empty_min,
        }
    }
}

/// Build a serializable report.
pub fn status_report(mgr: &PowerManager) -> StatusReport {
    let st = mgr.status();
    StatusReport {
        source: st.source,
        ac_online: st.ac_online,
        profile: mgr.active_profile(),
        cpu_governor: sysfs::cpu_governor(&mgr.root),
        platform_profile: sysfs::platform_profile(&mgr.root),
        supplies: st.supplies.iter().map(SupplyReport::from).collect(),
    }
}

/// Render status report as text.
pub fn render_text(r: &StatusReport) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let _ = writeln!(out, "Power source : {}", r.source.to_uppercase());
    let _ = writeln!(
        out,
        "AC online    : {}",
        if r.ac_online { "yes" } else { "no" }
    );
    let _ = writeln!(out, "Profile       : {}", r.profile.unwrap_or("unknown"));
    let _ = writeln!(
        out,
        "CPU governor  : {}",
        r.cpu_governor.as_deref().unwrap_or("-")
    );
    let _ = writeln!(
        out,
        "Platform      : {}",
        r.platform_profile.as_deref().unwrap_or("-")
    );
    for s in &r.supplies {
        let _ = writeln!(out);
        let _ = writeln!(out, "{} ({})", s.name, s.supply_type);
        if let Some(st) = &s.status {
            let _ = writeln!(out, "  status      : {st}");
        }
        if let Some(c) = s.capacity_pct {
            let _ = writeln!(out, "  capacity    : {c}%");
        }
        if let Some(m) = &s.model {
            let _ = writeln!(out, "  model       : {m}");
        }
        if let Some(o) = s.online {
            let _ = writeln!(out, "  online      : {}", if o { "yes" } else { "no" });
        }
        if let Some(cc) = s.cycle_count {
            let _ = writeln!(out, "  cycles      : {cc}");
        }
        if let Some(t) = s.time_to_empty_min {
            let _ = writeln!(out, "  empty in    : {t} min");
        }
    }
    out
}

/// Power errors.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum PowerError {
    /// Unknown profile id.
    #[error("unknown power profile: {0}")]
    UnknownProfile(String),
    /// Apply failure.
    #[error("apply failed: {0}")]
    Apply(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(tag: &str) -> (PathBuf, FakeRunner) {
        let base = std::env::temp_dir().join(format!("pwr-lib-{}-{}", std::process::id(), tag));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("sys/class/power_supply/BAT0")).unwrap();
        std::fs::write(base.join("sys/class/power_supply/BAT0/type"), "Battery\n").unwrap();
        std::fs::write(base.join("sys/class/power_supply/BAT0/capacity"), "55\n").unwrap();
        std::fs::write(
            base.join("sys/class/power_supply/BAT0/status"),
            "Discharging\n",
        )
        .unwrap();
        (base, FakeRunner::new())
    }

    #[test]
    fn manager_status_reads_fixture() {
        // Arrange
        let (root, mut r) = fixture("status");
        let mgr = PowerManager::new(&mut r, root.clone());
        // Act
        let st = mgr.status();
        // Assert
        assert_eq!(st.source, "battery");
        assert_eq!(st.battery.as_ref().unwrap().capacity_pct, Some(55));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn plan_profile_emits_governor_writes() {
        // Arrange
        let (root, mut r) = fixture("prof");
        let cpu = root.join("sys/devices/system/cpu/cpu0/cpufreq");
        std::fs::create_dir_all(&cpu).unwrap();
        std::fs::write(cpu.join("scaling_governor"), "schedutil\n").unwrap();
        let mgr = PowerManager::new(&mut r, root.clone());
        // Act
        let actions = mgr.plan_profile("power-saver").unwrap();
        // Assert
        assert!(actions.iter().any(
            |a| matches!(a, Action::WriteFile { content, .. } if content.contains("powersave"))
        ));
        assert!(actions.iter().any(
            |a| matches!(a, Action::WriteFile { path, .. } if path.ends_with("power-profile"))
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn set_profile_writes_files() {
        // Arrange — SysRunner so writes land in the fixture fs
        let (root, _fake) = fixture("set");
        let mut r = SysRunner;
        {
            let mut mgr = PowerManager::new(&mut r, root.clone());
            mgr.set_profile("balanced").unwrap();
        }
        // Assert — persisted profile file
        assert_eq!(
            std::fs::read_to_string(root.join("etc/sigmaos/power-profile"))
                .unwrap()
                .trim(),
            "balanced"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn sleep_plans_systemctl() {
        // Arrange
        let (root, mut r) = fixture("sleep");
        let mgr = PowerManager::new(&mut r, root);
        // Act
        let actions = mgr.plan_sleep(SleepTarget::Suspend);
        // Assert
        assert!(
            matches!(&actions[0], Action::Run { argv } if argv == &vec!["systemctl".to_string(), "suspend".to_string()])
        );
    }

    #[test]
    fn unknown_profile_errors() {
        // Arrange
        let (root, mut r) = fixture("bad");
        let mgr = PowerManager::new(&mut r, root.clone());
        // Act
        let res = mgr.plan_profile("turbo");
        // Assert
        assert!(matches!(res, Err(PowerError::UnknownProfile(_))));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn detect_active_from_fixture() {
        // Arrange
        let (root, mut r) = fixture("detect");
        let cpu = root.join("sys/devices/system/cpu/cpu0/cpufreq");
        std::fs::create_dir_all(&cpu).unwrap();
        std::fs::write(cpu.join("scaling_governor"), "powersave\n").unwrap();
        // Act + Assert
        assert_eq!(
            PowerManager::new(&mut r, root.clone()).active_profile(),
            Some("power-saver")
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
