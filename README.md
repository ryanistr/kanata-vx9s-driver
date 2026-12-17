![Kanata banner featuring Amane Kanata against a blue mountain skyline](docs/images/banner.jpg)

# Kanata

An independent desktop app for the **Fantech Kanata S VX9S** gaming mouse. Remap all six buttons, record macros, tune DPI stages and preview RGB lighting in one standalone app. Kanata talks directly to the mouse over USB, so Fantech software is not needed.

## Table of Contents

- [Supported Platforms](#supported-platforms)
- [Getting Started and Installation](#getting-started-and-installation)
  - [Windows](#windows)
  - [Linux](#linux)
- [Using the App](#using-the-app)
- [App Screenshots](#app-screenshots)
  - [Buttons](#buttons)
  - [Macros](#macros)
  - [Advanced](#advanced)
  - [Lighting](#lighting)
- [Highlighted Features](#highlighted-features)
- [More Available Features](#more-available-features)
  - [Extended Actions](#extended-actions)
  - [Macro Library and Editing](#macro-library-and-editing)
  - [DPI, Timing and Pointer Controls](#dpi-timing-and-pointer-controls)
  - [Lighting Controls](#lighting-controls)
  - [Profiles and Backups](#profiles-and-backups)
  - [Connection Status](#connection-status)
- [Credits and License](#credits-and-license)

## Supported Platforms

| Platform | Status |
| --- | --- |
| Windows x64 | Supported. Single portable app. |
| Linux x64 | Supported. Wayland and X11 verified. |
| macOS | Not planned. |

## Getting Started and Installation

Connect one VX9S mouse, open Kanata and wait for the USB connected status. Choose a profile, make your changes and click Apply. Kanata writes the settings to the mouse and reads them back to verify the result. Reload reads the mouse again and discards pending edits.

### Windows

Download [Kanata.exe](https://github.com/ryanistr/kanata-vx9s-driver/releases/latest/download/Kanata.exe) from the latest release and run it directly. There is no installer. You can also find it on the [Releases page](https://github.com/ryanistr/kanata-vx9s-driver/releases).

### Linux

Run this single command in a terminal. Enter your password if prompted.

```sh
curl -fsSL https://raw.githubusercontent.com/ryanistr/kanata-vx9s-driver/main/packaging/linux/install.sh | sh
```

The command downloads the latest Linux build, checks it against its checksum, installs Kanata with its launcher icon and adds the rule that lets your user access the mouse. Reconnect the mouse when it finishes, then open Kanata from your app launcher or taskbar.

To install by hand, download the Linux archive from the [Releases page](https://github.com/ryanistr/kanata-vx9s-driver/releases), extract it and run the included installer. Linux needs a Wayland or X11 desktop session, a working graphics driver and an installed desktop portal for file dialogs.

The Linux package is tested on Ubuntu 22.04, Ubuntu 24.04 and Debian 12. The binary needs GLIBC 2.35 or newer (`libc6`), `libudev1` and a desktop session with a software or hardware OpenGL renderer.

## Using the App

1. Connect one VX9S mouse and open Kanata. Wait for the top bar to show USB connected.
2. Choose one of the four local profiles, then configure it with the four tabs.
   - In Buttons, click a button on the mouse illustration or its label and choose an action, keyboard shortcut, saved macro or built-in action.
   - In Macros, create a macro, start recording and press Esc to stop. Select a step to edit its key or delay, set how playback runs, then assign the macro in Buttons.
   - In Advanced, select a DPI stage to tune its value and color, adjust the double-click interval and review pointer and scroll settings.
   - In Lighting, choose a lighting mode and adjust the controls it offers. Right-click the mouse preview to pick the White, Black or Pink shell.
3. Click Apply to write your changes to the mouse. Kanata reads the settings back to verify the write. Click Reload to read the mouse again and discard pending edits.
4. Open Backups to restore the previous save, save a copy of all four profiles, assignments and macros, or load a backup or profile on another PC.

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

- Remap all six buttons to mouse clicks, keyboard shortcuts, saved macros or built-in actions.
- Record, edit and assign macros with fixed repeat, toggle or hold playback.
- Tune the six DPI stages stored on the mouse.
- Preview 14 RGB lighting modes before writing them to the mouse.
- Keep four local profiles and carry your setup to another PC in one backup file.
- Confirm every applied change by reading the settings back from the mouse.

## More Available Features

Kanata also includes several controls that do not appear in the highlights above.

### Extended Actions

Each button can run extended actions such as Show Desktop, Double Click, Rapid Fire, LED Loop, DPI +, DPI -, Fn, Office, Game I, Game II, Game III, Browser, Media Player, Mail, Volume Up, Volume Down, Previous Track, Next Track, Mute, Play/Pause, Calculator, Copy, Paste, My Computer, Undo, Lock PC, Close Window, Select All and Search.

Keyboard shortcuts support A to Z, 0 to 9, F1 to F12, Enter, Esc, Backspace, Tab, Space and the arrow keys, with up to two modifiers chosen from Ctrl, Shift, Alt and Win.

### Macro Library and Editing

Macro steps can mix key and mouse events with delays, movement coordinates, DPI changes and lighting changes. Select any recorded step to edit it, or insert a new step before or after it. The library holds up to 256 macros across 12 groups, with up to 255 events in each macro.

Playback can repeat a set number of times from 1 to 255, start and stop on a key press, or run while held. Groups can be renamed or deleted, imported from DAT files, exported as DAT files or readable text lists, or reset together.

### DPI, Timing and Pointer Controls

The six DPI stages can be tuned from 200 to 7,200 DPI. Each stage has its own switch, so the DPI button can skip stages you do not use. Click a stage's color swatch to edit the lighting color for that stage.

The double-click interval adjusts from 8 to 296 milliseconds in 8-millisecond steps. Pointer sensitivity and scroll speed use your desktop mouse settings on Linux, where Kanata shows a note instead of inactive sliders.

### Lighting Controls

The 14 modes are DPI Breathing Effect, Cycle Breathing Effect, Light On, Flowing Water Effect, Mono Water Effect, Comet Streak, Neon, Ambilight, Flicker, Star Trek, Ripple, Enraptured, Button Response and LED Off.

Supported modes include a seven-color palette with a switch for each color, brightness and speed sliders, a symmetry toggle and direction choices such as Clockwise, Counterclockwise, Two way and Overwrite. Star Trek uses a fixed pattern and LED Off turns lighting off.

In Button Response mode, each button has its own switch and a choice of reaction effect. Click a button on the preview to see how it reacts. Right-click the mouse preview in Buttons or Lighting to choose the White, Black or Pink shell. Kanata starts with White and remembers that choice separately from your lighting settings.

### Profiles and Backups

Kanata stores all four profiles, assignments and macros for each user account on your computer. It also keeps your previous save automatically, so you can roll back one step from Backups. That menu can save a copy containing all four profiles, assignments and macros, open a full backup or a legacy single-profile file, and asks for confirmation before replacing your local data.

The mouse changes only when you click Apply. Reload rereads the mouse and discards pending edits. Reset returns the current profile to its default settings.

### Connection Status

The top bar shows USB connected when the mouse is ready. If the mouse is unplugged, Kanata shows a Mouse not detected message asking you to plug in the VX9S mouse and click Reconnect USB. The button stays available in the top bar so you can reconnect without restarting the app.

## Credits and License

Kanata is released under the [MIT License](LICENSE).

- Banner: [Amane Kanata](https://hololive.hololivepro.com/en/talents/amane-kanata/), [official portrait](https://hololive.hololivepro.com/wp-content/uploads/2024/07/Amane-Kanata_pr-img_01.png) cropped for the banner. Illustrator: **Oshioshio**. © COVER Corporation.
- Mouse previews: adapted from Fantech's [white, black and pink VX9S product images](https://fantechworld.com/products/kanata-s-vx9s).

The portrait, product imagery and trademarks belong to their respective owners and are outside the software license. This is an independent community project, unaffiliated with Fantech or COVER Corporation.
