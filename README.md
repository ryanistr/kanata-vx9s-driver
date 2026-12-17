![Kanata VX9S Mouse Driver — Amane Kanata against a blue mountain skyline](docs/images/banner.jpg)

# Kanata

An independent desktop driver for the **Fantech Kanata S VX9S** gaming mouse, written entirely in Rust. Remap all six buttons, record macros, tune DPI and preview RGB effects in one standalone app. It communicates directly with the mouse over USB, so you don't need the Fantech software.

**Pre-release.** Download the latest build from the [Releases page](https://github.com/ryanistr/kanata-vx9s-driver/releases).

| Platform | Status |
| --- | --- |
| Windows x64 | Working development build · single executable |
| Linux x64 | Verified on Wayland hardware · X11 build supported · single archive |
| macOS | Not planned |

## Set up your mouse

Connect one VX9S, open the app and wait for **USB connected**. Choose one of four local profiles, make your changes and click **Apply**. The app reads the settings back from the mouse to verify the write. **Reload** reads the mouse again and discards pending device changes.

### Assign buttons

Click a button on the mouse illustration or its label to open the matching assignment menu. Give a side button a keyboard shortcut, a media control or a saved macro.

**Right-click the mouse preview** in Buttons or Lighting to choose White, Black or Pink. Kanata starts with White and remembers your choice separately from your lighting settings.

![Buttons tab with six clickable labels linked to the assignment list](docs/images/buttons.png)

### Record a macro

Choose **+ New**, start **Record**, then press **Esc** to stop. Select a step to edit the key or delay. Set playback to repeat a fixed number of times, toggle on and off, or run while held. Assign the macro in **Buttons** and click **Apply**.

![Macro editor showing the four key-down and key-up events for A and B](docs/images/macros.png)

### Tune each DPI stage

Choose which of the six stages the DPI button cycles through. Set each stage to a supported value between **200 and 7,200 DPI** and give it a color. The dots on each slider show exactly where it will snap.

![Advanced settings with six color-coded DPI stages and stepped controls](docs/images/advanced.png)

## Windows

Download [Kanata.exe](https://github.com/ryanistr/kanata-vx9s-driver/releases/latest/download/Kanata.exe) from the latest release and run it directly. No installer is required.

## Linux

### Install with curl

Copy and run this command in a terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/ryanistr/kanata-vx9s-driver/main/packaging/linux/install.sh | sh
```

The script downloads the latest Linux x64 release, verifies its checksum, installs `kanata` under `/usr/local/bin`, adds the **Kanata** launcher and icon, and installs the udev rule so your user can access the mouse. Reconnect the mouse afterwards and launch **Kanata** from your app launcher or taskbar.

### Manual install

Download [Kanata-Linux-x64.tar.gz](https://github.com/ryanistr/kanata-vx9s-driver/releases/latest/download/Kanata-Linux-x64.tar.gz) from the [Releases page](https://github.com/ryanistr/kanata-vx9s-driver/releases), extract it and run the included installer:

```sh
mkdir Kanata-Linux-x64
tar -xzf Kanata-Linux-x64.tar.gz -C Kanata-Linux-x64
cd Kanata-Linux-x64
./install.sh
```

Or install the archive files manually:

```sh
sudo install -Dm755 kanata /usr/local/bin/kanata
sudo install -Dm644 kanata.png /usr/local/share/icons/hicolor/256x256/apps/kanata.png
sudo install -Dm644 kanata.desktop /usr/local/share/applications/kanata.desktop
sudo install -Dm644 99-kanata.rules /etc/udev/rules.d/99-kanata.rules
sudo udevadm control --reload-rules && sudo udevadm trigger
```

Profiles live in `$XDG_CONFIG_HOME/vx9s-standalone`, falling back to `~/.config/vx9s-standalone`. The app uses Wayland or X11 automatically and needs a working Vulkan or OpenGL driver, `libudev`, and an `xdg-desktop-portal` backend for file dialogs. Pointer sensitivity and scroll speed are controlled by your desktop's mouse settings; the DPI stages and double-click interval are stored on the mouse and work as on Windows.

### Try lighting before applying

Explore **14 lighting modes**, including Comet Streak, Ambilight and Button Response. Adjust the palette, brightness, speed or direction where supported. In **Button Response**, click a label on the mouse to try that button's effect. The preview is a simulation; timing and colors can differ on the hardware.

![White VX9S with an Ambilight preview and speed, symmetry and direction controls](docs/images/lighting.png)

## Backups

Kanata automatically keeps your previous save. To undo a change, choose **Backups → Restore previous save**. Click **Apply** when you're ready to update the mouse.

Moving to another PC? **Backups → Save a copy** puts all four profiles, assignments and macros in one file. Choose **Open backup or profile** on the other PC to load it.

## Credits and license

The driver code is available under the [MIT License](LICENSE).

- Banner: [Amane Kanata](https://hololive.hololivepro.com/en/talents/amane-kanata/), [official portrait](https://hololive.hololivepro.com/wp-content/uploads/2024/07/Amane-Kanata_pr-img_01.png) cropped for the banner. Illustrator: **Oshioshio**. © COVER Corporation.
- Mouse previews: adapted from Fantech’s [white, black and pink VX9S product images](https://fantechworld.com/products/kanata-s-vx9s).

The portrait, product imagery and trademarks belong to their respective owners and are outside the code license. This is an independent community project, unaffiliated with Fantech or COVER Corporation.
