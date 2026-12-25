# SigmaOS-power

Power management for SigmaOS — battery/AC monitoring via sysfs, CPU
power profiles, and suspend/hibernate/off/reboot actions.

Inspired by `power-profiles-daemon`, `upower`, and `systemd-logind`.

## Features

- `status` — enumerate `/sys/class/power_supply/*` supplies (battery
  capacity/status/cycles, AC online), CPU governor, platform profile;
  text or `--json` output.
- `profile list|show|set` — built-in profiles (`power-saver`,
  `balanced`, `performance`) lowered to per-CPU `scaling_governor`
  writes + ACPI `platform_profile` + persisted state at
  `/etc/sigmaos/power-profile`.
- `suspend|hibernate|off|reboot` — logind verbs via `systemctl`,
  `--dry-run` plans them without executing.
- Fixture-root reads (`--root`) make every path testable; all side
  effects go through the `Runner` abstraction (`SysRunner`/`FakeRunner`).

## Usage

```sh
sigmaos-power status
sigmaos-power status --json
sigmaos-power profile list
sigmaos-power profile set balanced        # writes sysfs (needs privileges)
sigmaos-power profile set performance --dry-run
sigmaos-power suspend --dry-run
```

## Build & Test

```sh
cargo build
cargo test            # 11 tests
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

- **Category:** System
- **Language:** Rust
- **License:** GPL-3.0-or-later
- **Provides:** `sigmaos-power`

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.
