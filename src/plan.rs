//! Action IR for power operations.

use serde::Serialize;

/// A single planned power operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// Write a sysfs/config file.
    WriteFile {
        /// Absolute path.
        path: String,
        /// Content.
        content: String,
        /// Octal mode override.
        mode: Option<String>,
        /// `user:group` owner override.
        owner: Option<String>,
    },
    /// Run an argv command (no shell) — used for logind sleep actions.
    Run {
        /// argv.
        argv: Vec<String>,
    },
    /// No-op with a reason (e.g. unsupported capability on this host).
    Skipped {
        /// reason.
        reason: String,
    },
}

impl Action {
    /// One-line description.
    pub fn describe(&self) -> String {
        match self {
            Action::WriteFile { path, .. } => format!("write {path}"),
            Action::Run { argv } => format!("run {}", argv.join(" ")),
            Action::Skipped { reason } => format!("skip: {reason}"),
        }
    }
}

/// Sleep/suspend target actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SleepTarget {
    /// Suspend to RAM.
    Suspend,
    /// Hibernate to disk.
    Hibernate,
    /// Power off.
    Off,
    /// Reboot.
    Reboot,
}

/// Map a sleep target to the logind/systemd command argv.
pub fn sleep_command(target: SleepTarget) -> Vec<String> {
    let verb = match target {
        SleepTarget::Suspend => "suspend",
        SleepTarget::Hibernate => "hibernate",
        SleepTarget::Off => "poweroff",
        SleepTarget::Reboot => "reboot",
    };
    vec!["systemctl".into(), verb.into()]
}
