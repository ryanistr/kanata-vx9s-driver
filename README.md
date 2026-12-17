![Kanata VX9S mouse against a blue mountain skyline](docs/images/banner.jpg)

# Kanata

An independent desktop app for the Fantech Kanata S VX9S gaming mouse. Remap the buttons, record macros, tune DPI stages and preview lighting in one standalone app.

## Table of Contents

- [Supported Platforms](#supported-platforms)
- [Getting Started and Installation](#getting-started-and-installation)
- [Using the App](#using-the-app)
- [App Screenshots](#app-screenshots)
- [Highlighted Features](#highlighted-features)
- [Detailed Features](#detailed-features)
- [Credits and License](#credits-and-license)

## Supported Platforms

| Platform | Availability |
| --- | --- |
| Windows x64 | Supported, single portable app |
| Linux x64 | Supported on Wayland and X11 |
| macOS | Not planned |

## Getting Started and Installation

Connect one VX9S mouse, open Kanata and wait for USB connected in the top corner. Pick one of the four profiles, change any settings you need and click Apply. Kanata writes the settings to the mouse and reads them back to confirm the write. Reload reads the mouse again and discards pending edits.

### Windows

[Download Kanata for Windows](https://github.com/ryanistr/kanata-vx9s-driver/releases/latest/download/Kanata.exe) and run it directly. No installer is needed.

### Linux

Run this command in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/ryanistr/kanata-vx9s-driver/main/packaging/linux/install.sh | sh
```

The installer downloads the latest Linux build, checks the download, installs Kanata with its launcher icon and sets up access to the mouse. Reconnect the mouse, then open Kanata from your app launcher or taskbar.

To install manually, download the [Linux build](https://github.com/ryanistr/kanata-vx9s-driver/releases/latest/download/Kanata-Linux-x64.tar.gz) from the Releases page, extract the archive and run the installer inside it. Kanata needs a Wayland or X11 desktop session and a working graphics driver.

## Using the App

Start by connecting one VX9S mouse and opening Kanata. The top corner shows USB connected once the mouse is ready, and the profile selector lets you switch between four local setups.

### Assign buttons

Click a button on the mouse illustration or its label to open the assignment menu. Choose a click action, keyboard shortcut, media control, system action or saved macro. Right-click the mouse preview in the Buttons or Lighting tab to switch between the White, Black and Pink shells. Kanata starts with White and keeps this choice separate from your lighting settings.

### Record macros

Choose New to create a macro, start Record and press Esc to stop. Select a step to edit its key or delay, then set playback to repeat a fixed number of times, toggle on and off, or run while held. Assign the macro in the Buttons tab and click Apply.

### Tune DPI and pointer settings

Enable the DPI stages the DPI button should cycle through, set each stage between 200 and 7,200 DPI and give each stage its own color. Pointer sensitivity and scroll speed follow the mouse settings in your desktop. The double-click interval is stored on the mouse.

### Preview lighting

Pick one of the 14 lighting modes and adjust palette, brightness, speed, symmetry or direction where the mode supports it. In Button Response, click a mouse label to test that button's effect. The preview is a simulation, so timing and colors can differ on the mouse.

### Apply, reload and backups

Click Apply to send changes to the mouse and verify the result by reading it back. Reload reads the mouse again and discards pending changes. Kanata keeps your previous save automatically, and Backups then Restore previous save brings it back. Save a copy stores all four profiles, assignments and macros in one file for another PC, and Open backup or profile loads that file.

## App Screenshots

### Buttons

![Buttons tab with six clickable labels linked to the assignment menu](docs/images/buttons.png)

### Macros

![Macro editor showing recorded key events and delays](docs/images/macros.png)

### Advanced

![Advanced tab with six color-coded DPI stages and stepped sliders](docs/images/advanced.png)

### Lighting

![White VX9S with an Ambilight preview and lighting controls](docs/images/lighting.png)

## Highlighted Features

- Remap all six mouse buttons to clicks, keyboard shortcuts, media controls, system actions or macros.
- Record and edit macros with fixed repeat, toggle and hold playback.
- Set six DPI stages from 200 to 7,200 DPI with loop selection and a color for each stage.
- Keep four local profiles with automatic previous-save backup and single-file backup and restore.
- Try 14 lighting modes in a live preview and switch between White, Black and Pink shells.
- Apply changes over a direct USB connection and read them back to verify the write.

## Detailed Features

### Button actions

Button assignments cover standard clicks, Backward, Forward, DPI Loop, saved macros and keyboard shortcuts with up to two modifiers. Extended actions include Show Desktop, Double Click, Rapid Fire, LED Loop, DPI Up, DPI Down, Fn, Office, three Game modes, Browser, Media Player, Mail, volume and playback controls, Calculator, Copy, Paste, My Computer, Undo, Lock PC, Close Window, Select All and Search.

### Macro tools

Edit individual key-down and key-up events and delays, insert new events into a recording and manage macros in groups. Import and export macro groups in DAT or readable text format. Playback can repeat a fixed number of times, toggle on and off, or run while the assigned button is held.

### DPI and click tuning

The six DPI stages can each be enabled or excluded from the DPI loop and set anywhere from 200 to 7,200 DPI. Each stage has its own color. The double-click interval is adjustable from 8 to 296 milliseconds. Pointer sensitivity and scroll speed use your desktop's mouse settings instead of overriding them.

### Lighting modes

Kanata includes DPI Breathing Effect, Cycle Breathing Effect, Light On, Flowing Water Effect, Mono Water Effect, Comet Streak, Neon, Ambilight, Flicker, Star Trek, Ripple, Enraptured, Button Response and LED Off. Use the cycle color mask, palette, brightness, speed, symmetry and direction controls where the mode supports them.

### Profiles and backups

Four local profiles store assignments and macros locally between restarts. Kanata keeps the previous save for rollback, accepts legacy single-profile backups, and exports all profiles, assignments and macros to one backup file.

## Credits and License

Kanata is available under the [MIT License](LICENSE).

- Banner: [Amane Kanata](https://hololive.hololivepro.com/en/talents/amane-kanata/), [official portrait](https://hololive.hololivepro.com/wp-content/uploads/2024/07/Amane-Kanata_pr-img_01.png) cropped for the banner. Illustrator: Oshioshio. Copyright COVER Corporation.
- Mouse previews: adapted from Fantech's [white, black and pink VX9S product images](https://fantechworld.com/products/kanata-s-vx9s).

The portrait, product imagery and trademarks belong to their respective owners and sit outside the software license. This is an independent community project, unaffiliated with Fantech or COVER Corporation.
