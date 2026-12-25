# SigmaOS-power — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-power` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** Power management — sysfs battery/AC monitoring, CPU power profiles (power-saver/balanced/performance), logind sleep actions
- **Working State:** **Implemented — core engine + CLI complete**
- **Declared Maturity:** `Beta`
- **Test Evidence:** 11 unit tests (sysfs collectors, status aggregation, profile planning/application, sleep planning, active-profile detection); fmt/clippy clean; CLI verified live against host sysfs (BAT1/ACAD detected, governor writes planned deterministically)
- **Primary Language & Build:** `Rust` (`Cargo.toml`)

## 2. Architecture

- `src/sysfs.rs` — fixture-root collectors: `power_supply` enumeration (type/status/capacity/model/online/energy/cycles/time-to-empty), AC-vs-battery source resolution, CPU governor + platform_profile reads.
- `src/profiles.rs` — `power-saver`/`balanced`/`performance` profile table (upstream `powerprofilesctl` names), heuristic `detect_active`, `plan_set` lowering to sorted per-CPU `scaling_governor` + ACPI `platform_profile` writes + `/etc/sigmaos/power-profile` persistence.
- `src/plan.rs` — `Action` IR (`WriteFile`/`Run`/`Skipped`) + `SleepTarget` → `systemctl` argv.
- `src/runner.rs` — `Runner` trait, `SysRunner` (atomic tmp+rename writes), `FakeRunner`.
- `src/lib.rs` — `PowerManager` facade, `StatusReport`/`SupplyReport` serde types, text renderer.
- `src/main.rs` — `sigmaos-power` CLI.

## 3. What's next

- D-Bus `org.freedesktop.login1` sleep inhibitors + `HandleLidSwitch` policy awareness.
- `upower`-compatible history (`/var/lib/upower`) and charge-threshold support.
- GUI: battery icon + profile switcher for the SigmaOS shell (GNOME/KDE style indicator).
- `system76-power`-style platform quirks layer (firmware-specific profiles).
