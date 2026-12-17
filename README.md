![Kanata — Amane Kanata against a blue mountain skyline](docs/images/banner.jpg)

# Kanata

An independent desktop app for the **Fantech Kanata S VX9S** gaming mouse. Remap all six buttons, record macros, tune DPI stages and preview RGB lighting in one standalone app — no Fantech software needed.

## Table of Contents

- [Supported Platforms](#supported-platforms)
- [Getting Started and Installation](#getting-started-and-installation)
- [Using the App](#using-the-app)
- [App Screenshots](#app-screenshots)
- [Highlighted Features](#highlighted-features)
- [Detailed Features](#detailed-features)
- [Credits and License](#credits-and-license)

## Supported Platforms

| Platform | Status |
| --- | --- |
| Windows x64 | Supported · single portable app |
| Linux x64 | Supported · Wayland and X11 |
| macOS | Not planned |

## Getting Started and Installation

Connect one VX9S mouse, open Kanata and wait for **USB connected**. Choose a profile, make your changes and click **Apply**. Kanata writes the settings to the mouse and reads them back to verify the result. **Reload** reads the mouse again and discards pending changes.

### Windows

Download **Kanata.exe** from the latest [Releases page](https://github.com/ryanistr/kanata-vx9s-driver/releases) and run it directly. No installer is required.

### Linux

Run this single command in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/ryanistr/kanata-vx9s-driver/main/packaging/linux/install.sh | sh
```

The installer downloads the latest Linux release, verifies its checksum, installs **Kanata** with its launcher icon and adds the rule that lets your user access the mouse. Reconnect the mouse afterwards, then open **Kanata** from your app launcher or taskbar.

You can also download the Linux archive from the [Releases page](https://github.com/ryanistr/kanata-vx9s-driver/releases), extract it and run the included installer. Linux requires a standard desktop session (Wayland or X11), a working graphics driver and an installed desktop portal.

## Using the App

Kanata keeps four local profiles. Pick one, then use the four tabs to configure your mouse.

- **Buttons** — Click a button on the mouse illustration or its label to assign an action, keyboard shortcut or saved macro.
- **Macros** — Create a macro, start recording and press **Esc** to stop. Edit keys and delays, then assign the macro in **Buttons**.
- **Advanced** — Enable or disable DPI stages, set each stage between 200 and 7,200 DPI with its own color, and adjust the double-click interval. Pointer sensitivity and scroll speed follow your desktop mouse settings.
- **Lighting** — Choose from 14 lighting modes and adjust palette, brightness, speed, symmetry and direction where supported. The preview is a simulation, so timing and colors may differ on the hardware.

**Right-click the mouse preview** in Buttons or Lighting to choose a White, Black or Pink shell. Kanata starts with White and remembers your choice separately from your lighting settings.

Click **Apply** to write changes to the mouse. Use **Reload** to read the mouse again and discard pending edits.

### Backups

Kanata automatically keeps your previous save. Choose **Backups → Restore previous save** to undo a change. To move your setup to another PC, choose **Backups → Save a copy** to store all four profiles, assignments and macros in one file, then load it with **Open backup or profile** on the other machine.

## App Screenshots

### Buttons

![Buttons tab with six clickable labels linked to the assignment list](docs/images/buttons.png)

### Macros

![Macro editor showing recorded key-down and key-up events](docs/images/macros.png)

### Advanced

![Advanced settings with six color-coded DPI stages and stepped controls](docs/images/advanced.png)

### Lighting

![White VX9S with an Ambilight preview and lighting controls](docs/images/lighting.png)

## Highlighted Features

- Remap all six mouse buttons to clicks, keyboard shortcuts, media controls, system commands or macros.
- Record and edit macros with fixed repeat, toggle or hold playback.
- Six tunable DPI stages from 200 to 7,200 DPI, each with its own color and loop toggle.
- Four local profiles with automatic previous-save backup and single-file backup and restore.
- 14 lighting modes with live preview and separate White, Black and Pink shell choices.
- Direct USB communication with readback verification of every applied change.

## Detailed Features

### Button Assignments

Choose from standard clicks, Backward, Forward, DPI Loop, keyboard shortcuts with up to two modifiers, saved macros and extended actions. Extended actions include Show Desktop, Double Click, Rapid Fire, LED Loop, DPI Up, DPI Down, Fn, Office, Game modes, Browser, Media Player, Mail, volume and playback controls, Calculator, Copy, Paste, My Computer, Undo, Lock PC, Close Window, Select All and Search.

### Macros

Record key presses and delays, then edit individual steps, insert new events or reorder the sequence. Macros support repeat a fixed number of times, toggle on and off, or run while held. Import and export groups in DAT or readable text format. Assign macros to any button in the Buttons tab and apply.

### Pointer and DPI Controls

The Advanced tab stores six DPI stages on the mouse. Enable the stages the DPI button should cycle through, set each from 200 to 7,200 DPI and give each stage its own color. The double-click interval is adjustable from 8 to 296 milliseconds. Pointer sensitivity and scroll speed use your desktop's own mouse settings.

### Lighting Modes

Kanata includes 14 lighting modes: DPI Breathing Effect, Cycle Breathing Effect, Light On, Flowing Water Effect, Mono Water Effect, Comet Streak, Neon, Ambilight, Flicker, Star Trek, Ripple, Enraptured, Button Response and LED Off. Adjust palette, cycle color mask, brightness, speed, symmetry and direction where the mode supports it. In Button Response, click a label to preview that button's effect.

### Profiles and Backups

Four local profiles store assignments and macros. Kanata writes changes atomically and keeps the previous save for easy rollback. Export all profiles, assignments and macros to one backup file and import it on another computer. Kanata also accepts legacy single-profile backups.

## Credits and License

Kanata is released under the [MIT License](LICENSE).

- Banner: [Amane Kanata](https://hololive.hololivepro.com/en/talents/amane-kanata/), [official portrait](https://hololive.hololivepro.com/wp-content/uploads/2024/07/Amane-Kanata_pr-img_01.png) cropped for the banner. Illustrator: **Oshioshio**. © COVER Corporation.
- Mouse previews: adapted from Fantech's [white, black and pink VX9S product images](https://fantechworld.com/products/kanata-s-vx9s).

The portrait, product imagery and trademarks belong to their respective owners and are outside the software license. This is an independent community project, unaffiliated with Fantech or COVER Corporation.
