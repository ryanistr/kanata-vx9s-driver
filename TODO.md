# Roadmap

## Linux desktop port

The Linux x64 build is packaged in CI and has been verified with a VX9S on Wayland and X11, including USB access, profiles, lighting preview and host controls.

- [x] Move the Windows-specific startup, motion preference, profile location and host mouse settings behind platform-specific functions. Preserve the current Windows data directory.
- [x] Enable Linux GUI dependencies in `Cargo.toml` and build the desktop binary on GitHub Actions.
- [x] Verify Wayland on hardware, including window dragging, scaling, file dialogs and the taskbar icon.
- [x] Verify the X11 session path on hardware (KDE Plasma X11 backend via XWayland: window, dragging, file dialogs, taskbar icon and USB access).
- [x] Store Linux profiles under `$XDG_CONFIG_HOME` with a `~/.config` fallback and verify profile persistence across restarts.
- [ ] Test DAT macro transfer between Windows and Linux.
- [x] Select a Linux HID backend and document a device-scoped `udev` rule; verify interface and usage selection on hardware.
- [ ] Verify reconnects, permission errors and multiple-device handling on Linux.
- [x] Use desktop settings for pointer speed and scrolling where supported. Clearly explain unavailable controls rather than displaying sliders that do nothing.
- [ ] Compare read-only snapshots across Windows and Linux, and verify a reversible hardware change with readback and restore for buttons, DPI, lighting and macros.
- [x] Package the Linux build in CI and document runtime dependencies and USB permissions.
- [x] Check the packaged Linux archive on a clean machine and document tested distributions (Ubuntu 22.04, Ubuntu 24.04 and Debian 12 in clean containers).

## Preview and hardware checks

At minimum speed, the reported DPI fade-out takes 10 s; Cycle Breathing and Neon change color every 10 s; Enraptured moves every 1 s; Flowing Water completes one center-to-sides-center tide in 3 s with symmetry on and a slow side fill with quick return with symmetry off; Two way alternates clockwise and counterclockwise; Overwrite alternates left-to-right and right-to-left color sweeps with symmetry off and spreads from the center with symmetry on; Mono Water changes color every 1 s, growing from the center with symmetry on and sliding side to side with symmetry off; Comet Streak plays for 1 s then stays off for 1 s; Flicker alternates sides and center with a new color every 0.5 s (1 s full cycle); Ripple fades sides for 1 s, center for 1 s, stays fully lit for 1 s and changes color every 10 s, with each zone returning on a fast ease-out glow. The DPI fade-in and faster stops are estimates. Verify the exact color sequence for Flicker and Enraptured.

- [ ] Measure actual LED periods at all six speed levels per adjustable effect. Record mode, direction, symmetry and measured seconds per pass. Replace estimates in `src/preview.rs` only where supported by observations.
- [ ] Compare clockwise, counterclockwise, mirrored and two-way travel on hardware. Check one-shot response duration for each of the four button effects.
- [ ] Verify Fn combinations, profile selection, mode cycling and higher macro LED color indices before adding or expanding support.

## Before publication

- [x] Review the banner, screenshot data, artwork credits and redistribution terms, and check tracked history for private data and obsolete third-party assets.
- [x] Recheck Windows and Linux CI builds and update the README platform table and Linux instructions to match the artifacts.
- [x] Recheck backups and restore, and packaged builds on clean systems (save a copy, restore previous save, restore a full backup, previous-save rotation and atomic writes rechecked on Linux; packaged builds rechecked in clean containers).
- [x] Get explicit owner approval for public repository visibility.
- [x] Push a version tag to publish the first release (owner approved); tag-triggered GitHub Actions workflow builds and publishes Linux and Windows assets. Published [v0.1.0](https://github.com/ryanistr/kanata-vx9s-driver/releases/tag/v0.1.0).
