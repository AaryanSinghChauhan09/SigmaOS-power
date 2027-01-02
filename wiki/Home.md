# SigmaOS-power

Power management — sysfs battery/AC monitoring, CPU power profiles (power-saver/balanced/performance), logind sleep actions

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `sigmaos-power`
- **Depends on:** none declared
- **Test evidence:** `11 unit tests; cargo test green; live sysfs smoke test`
- **Next milestone:** D-Bus sleep inhibitors, charge thresholds, shell GUI

## Modules

- `plan`
- `profiles`
- `runner`
- `sysfs`

## Overview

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

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-power)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
