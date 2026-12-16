# Working on Kanata VX9S Driver

## Project rules

- Always use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/) for every Git commit, including merges and reverts. Write `type(scope): short imperative description`, with an optional scope and `!` for breaking changes. Examples: `feat(lighting): add preview controls`, `fix(usb): retry initial snapshot`, `docs: update platform support`. Preserve this format when squashing.

- Keep the repository private until the owner explicitly approves a visibility change. Do not create a release, draft release or release tag without separate approval.
- **Use GitHub Actions for all Rust compilation and tests.** Never run local `cargo build`, `cargo test`, `cargo run`, `cargo check` or other commands that compile Rust. Use `.github/workflows/build.yml` and verify the run belongs to the intended commit.
- Windows x64 is the working desktop target. Linux is future work in [TODO.md](TODO.md). The Ubuntu library job does not build a Linux app. macOS is out of scope.
- Ship one standalone executable with embedded assets. Do not introduce dependencies on the vendor utility, a runtime installer or external scripts. Keep the existing crate name and Windows profile path compatible.
- Keep the README focused on the user experience. Use real app screenshots with sample data, credit third-party art and distinguish planned platforms from available builds.

## Code map

| Path | Responsibility |
| --- | --- |
| `src/main.rs` | App startup, USB transport, Windows settings, Apply/Reload, dialogs and recording |
| `src/lib.rs` | Profile model, validation, device block codec and tests |
| `src/events.rs`, `src/library.rs` | Macro events, playback, library ordering and persistence |
| `src/horizon.rs`, `src/studio.rs` | Main interface and macro editor |
| `src/preview.rs` | Local lighting simulation and mouse hit targets |
| `assets/`, `build.rs` | Embedded artwork and Windows resources; `vx9s.svg` is the icon master |
| `docs/images/` | README banner and curated screenshots |

## Hardware and data

- Target one VX9S only: USB `30FA:1040`, interface 1, usage `FF01:1`, report `07`, eight bytes. Preserve unknown blocks, the hardware slot order, dirty-block writes, readback checks and rollback.
- Hover, preview and draft edits must not write to the mouse. Keep preview timing and direction separate from the USB encoding. Verify physical behavior separately from screen animation.
- Preserve four local profiles, macro order, assignments and recovery of assigned macros. Keep saves atomic. A full JSON backup includes all profiles and macros. Accept legacy single-profile JSON and keep DAT macro exchange. One recording must rotate the recovery copy only once.
- White is the default shell. Keep `preview-color.txt` separate from device settings and profiles.
- For UI tests use a temporary `LOCALAPPDATA` and synthetic data. Confirm the foreground window belongs to the test process before sending input. Stop only test-owned processes. Hardware tests require authorization, a fresh snapshot and restoration verified by readback.
- Keep personal profiles, captures, logs, local tooling and binaries out of Git. Inspect the staged file list before pushing.

## Review checklist

1. Run `git diff --check` and review the diff, including binary assets. Preserve existing line endings. Keep `Cargo.lock` aligned with the Actions build.
2. For code changes, verify the Ubuntu and Windows library tests and the Windows executable job. Download `VX9S-Windows-x64` from that exact run and verify its digest before testing.
3. Check affected screens at actual size. Keep the mouse uncropped, controls borderless, discrete slider stops visible, and hover targets stable. Respect reduced motion and keep animation localized to the preview.
4. Report what was tested, what remains approximate and the commit under review. Update [TODO.md](TODO.md) when work is completed.
