# Roadmap

## Linux desktop port

The Ubuntu job currently tests the shared Rust library. Start with a read-only Linux desktop build; enable hardware writes after verifying the transport on a real VX9S.

- [ ] Move the Windows-specific startup, motion preference, profile location and host mouse settings behind platform-specific functions. Preserve the current Windows data directory.
- [ ] Enable Linux GUI dependencies in `Cargo.toml` and build the desktop binary on GitHub Actions. Test both Wayland and X11, including window dragging, scaling, file dialogs and the taskbar icon.
- [ ] Store Linux profiles under `$XDG_CONFIG_HOME` with a `~/.config` fallback. Test atomic saves, restart, JSON profiles and DAT macro transfer between platforms.
- [ ] Select a Linux HID backend and document a device-scoped `udev` rule for unprivileged access. Verify interface and usage selection, reconnects, permission errors and multiple-device handling.
- [ ] Use desktop settings for pointer speed and scrolling where supported. Clearly explain unavailable controls rather than displaying sliders that do nothing.
- [ ] Compare read-only snapshots across Windows and Linux. With permission, test one reversible change at a time, verify readback and restore the original snapshot. Include buttons, DPI, lighting and macros.
- [ ] Package a Linux build in CI, check its runtime dependencies on a clean machine and document supported distributions and USB permissions.

## Preview and hardware checks

- [ ] Measure actual LED periods at all six speed levels per adjustable effect. Record mode, direction, symmetry and measured seconds per pass. Replace estimates in `src/preview.rs` only where supported by observations.
- [ ] Compare clockwise, counterclockwise, mirrored and two-way travel on hardware. Check one-shot response duration for each of the four button effects.
- [ ] Verify Fn combinations, profile selection, mode cycling and higher macro LED color indices before adding or expanding support.

## Before publication

- [ ] Review the banner, screenshot data, artwork credits and redistribution terms. Check tracked history for private data and obsolete third-party assets before changing visibility.
- [ ] Recheck Windows and Linux builds, backups and restore on clean systems. Update the README platform table and download instructions to match the actual artifacts.
- [ ] Get explicit owner approval for repository visibility and separately for the first release. No release is scheduled.
