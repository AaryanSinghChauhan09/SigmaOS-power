//! System interaction abstraction — mirrors the fleet's Runner pattern.

use crate::plan::Action;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Runner errors.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RunnerError {
    /// Command failed.
    #[error("command failed: {cmd}: {err}")]
    Command {
        /// argv display.
        cmd: String,
        /// error text.
        err: String,
    },
    /// I/O error.
    #[error("io error on {path}: {err}")]
    Io {
        /// path.
        path: String,
        /// error.
        err: String,
    },
}

/// System interaction surface.
pub trait Runner {
    /// Run argv, return stdout.
    fn run(&mut self, argv: &[String]) -> Result<String, RunnerError>;
    /// Read file (missing → None).
    fn read_file(&self, path: &Path) -> Result<Option<String>, RunnerError>;
    /// Atomic-ish file write with optional mode.
    fn write_file(
        &mut self,
        path: &Path,
        content: &str,
        mode: Option<&str>,
    ) -> Result<(), RunnerError>;
    /// Path exists.
    fn exists(&self, path: &Path) -> bool;
}

/// Real-system runner.
pub struct SysRunner;

impl Runner for SysRunner {
    fn run(&mut self, argv: &[String]) -> Result<String, RunnerError> {
        let display = argv.join(" ");
        let out = std::process::Command::new(&argv[0])
            .args(&argv[1..])
            .output()
            .map_err(|e| RunnerError::Command {
                cmd: display.clone(),
                err: e.to_string(),
            })?;
        if !out.status.success() {
            return Err(RunnerError::Command {
                cmd: display,
                err: format!(
                    "exit {}: {}",
                    out.status,
                    String::from_utf8_lossy(&out.stderr).trim()
                ),
            });
        }
        Ok(String::from_utf8_lossy(&out.stdout).to_string())
    }

    fn read_file(&self, path: &Path) -> Result<Option<String>, RunnerError> {
        match std::fs::read_to_string(path) {
            Ok(s) => Ok(Some(s)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(RunnerError::Io {
                path: path.display().to_string(),
                err: e.to_string(),
            }),
        }
    }

    fn write_file(
        &mut self,
        path: &Path,
        content: &str,
        mode: Option<&str>,
    ) -> Result<(), RunnerError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| RunnerError::Io {
                path: parent.display().to_string(),
                err: e.to_string(),
            })?;
        }
        let tmp = path.with_extension("tmp-sigmaos-power");
        std::fs::write(&tmp, content).map_err(|e| RunnerError::Io {
            path: tmp.display().to_string(),
            err: e.to_string(),
        })?;
        if let Some(m) = mode {
            use std::os::unix::fs::PermissionsExt;
            let bits =
                u32::from_str_radix(m.trim_start_matches('0'), 8).map_err(|_| RunnerError::Io {
                    path: path.display().to_string(),
                    err: format!("bad mode '{m}'"),
                })?;
            std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(bits)).map_err(|e| {
                RunnerError::Io {
                    path: tmp.display().to_string(),
                    err: e.to_string(),
                }
            })?;
        }
        std::fs::rename(&tmp, path).map_err(|e| RunnerError::Io {
            path: path.display().to_string(),
            err: e.to_string(),
        })
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
}

/// In-memory runner for tests.
#[derive(Default)]
pub struct FakeRunner {
    /// path → content.
    pub files: BTreeMap<PathBuf, String>,
    /// recorded commands.
    pub commands: Vec<Vec<String>>,
}

impl FakeRunner {
    /// New fake.
    pub fn new() -> Self {
        Self::default()
    }
    /// Seed a file.
    pub fn seed(&mut self, path: &str, content: &str) {
        self.files.insert(PathBuf::from(path), content.to_string());
    }
}

impl Runner for FakeRunner {
    fn run(&mut self, argv: &[String]) -> Result<String, RunnerError> {
        self.commands.push(argv.to_vec());
        Ok(String::new())
    }
    fn read_file(&self, path: &Path) -> Result<Option<String>, RunnerError> {
        Ok(self.files.get(path).cloned())
    }
    fn write_file(
        &mut self,
        path: &Path,
        content: &str,
        mode: Option<&str>,
    ) -> Result<(), RunnerError> {
        self.files.insert(path.to_path_buf(), content.to_string());
        let _ = mode;
        Ok(())
    }
    fn exists(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }
}

/// Apply one action.
pub fn apply_action(r: &mut dyn Runner, a: &Action) -> Result<(), RunnerError> {
    match a {
        Action::WriteFile {
            path,
            content,
            mode,
            owner: _,
        } => r.write_file(Path::new(path), content, mode.as_deref()),
        Action::Run { argv } => r.run(argv).map(|_| ()),
        Action::Skipped { .. } => Ok(()),
    }
}
