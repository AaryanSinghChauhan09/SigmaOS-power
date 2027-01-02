#![forbid(unsafe_code)]

use sigmaos_power::{status_report, PowerManager, SleepTarget, SysRunner};
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() -> &'static str {
    "Usage: sigmaos-power <command> [options]\n\
     \n\
     Commands:\n\
     \x20 status                 Show power supplies, source, governor, profile\n\
     \x20 profile list           List built-in power profiles\n\
     \x20 profile show           Show active profile\n\
     \x20 profile set <id>       Apply a profile (power-saver|balanced|performance)\n\
     \x20 suspend                Suspend to RAM\n\
     \x20 hibernate              Hibernate to disk\n\
     \x20 off                    Power off\n\
     \x20 reboot                 Reboot\n\
     \n\
     Options:\n\
     \x20 --dry-run              Plan only (for profile/sleep actions)\n\
     \x20 --json                 Emit machine-readable output\n\
     \x20 --root <dir>           Filesystem root for sysfs reads (default /)\n\
     \x20 -h, --help             Show this help"
}

struct Cli {
    positional: Vec<String>,
    json: bool,
    dry_run: bool,
    root: PathBuf,
}

fn parse_args(args: &[String]) -> Result<Cli, String> {
    let mut cli = Cli {
        positional: Vec::new(),
        json: false,
        dry_run: false,
        root: PathBuf::from("/"),
    };
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => cli.json = true,
            "--dry-run" => cli.dry_run = true,
            "--root" => {
                i += 1;
                cli.root = args.get(i).ok_or("--root requires a path")?.into();
            }
            s if s.starts_with("--root=") => cli.root = s[7..].into(),
            s if s.starts_with('-') => return Err(format!("unknown option: {s}")),
            s => cli.positional.push(s.to_string()),
        }
        i += 1;
    }
    if cli.positional.is_empty() || cli.positional.len() > 3 {
        return Err("expected <command> [args]".to_string());
    }
    Ok(cli)
}

fn cmd_status(mgr: &mut PowerManager, json: bool) -> ExitCode {
    let report = status_report(mgr);
    if json {
        println!("{}", serde_json::to_string_pretty(&report).unwrap());
    } else {
        print!("{}", sigmaos_power::render_text(&report));
    }
    ExitCode::SUCCESS
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        eprintln!("{}", usage());
        return Ok(if args.is_empty() {
            ExitCode::from(2)
        } else {
            ExitCode::SUCCESS
        });
    }
    let cli = parse_args(&args)?;
    let mut runner = SysRunner;
    let mut mgr = PowerManager::new(&mut runner, cli.root.clone());
    let p = cli.positional.as_slice();

    match p {
        [cmd] if cmd == "status" => Ok(cmd_status(&mut mgr, cli.json)),
        [a, b] if a == "profile" && b == "list" => {
            use sigmaos_power::PROFILES;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(PROFILES).unwrap());
            } else {
                for prof in PROFILES {
                    println!("{:<15} {}", prof.id, prof.description);
                }
            }
            Ok(ExitCode::SUCCESS)
        }
        [a, b] if a == "profile" && b == "show" => {
            let active = mgr.active_profile().unwrap_or("unknown");
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&serde_json::json!({"profile": active})).unwrap()
                );
            } else {
                println!("active profile: {active}");
            }
            Ok(ExitCode::SUCCESS)
        }
        [a, b, id] if a == "profile" && b == "set" => {
            let actions = if cli.dry_run {
                mgr.plan_profile(id).map_err(|e| e.to_string())?
            } else {
                mgr.set_profile(id).map_err(|e| e.to_string())?
            };
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&actions).unwrap());
            } else if cli.dry_run {
                for act in &actions {
                    println!("{}", act.describe());
                }
                println!("(dry-run: {} action(s) planned)", actions.len());
            } else {
                println!("profile set to {id} ({} action(s))", actions.len());
            }
            Ok(ExitCode::SUCCESS)
        }
        [cmd] if matches!(cmd.as_str(), "suspend" | "hibernate" | "off" | "reboot") => {
            let target = match cmd.as_str() {
                "suspend" => SleepTarget::Suspend,
                "hibernate" => SleepTarget::Hibernate,
                "off" => SleepTarget::Off,
                _ => SleepTarget::Reboot,
            };
            let actions = mgr.plan_sleep(target);
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&actions).unwrap());
            } else if cli.dry_run {
                for act in &actions {
                    println!("{}", act.describe());
                }
            } else {
                for act in &actions {
                    sigmaos_power::apply_action(&mut runner, act)
                        .map_err(|e| format!("sleep action failed: {e}"))?;
                }
                println!("{cmd} requested");
            }
            Ok(ExitCode::SUCCESS)
        }
        _ => Err(format!("unknown command '{}'\n{}", p.join(" "), usage())),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("sigmaos-power: {e}");
            ExitCode::from(2)
        }
    }
}
