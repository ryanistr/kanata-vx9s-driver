![Kanata S VX9S Mouse Driver — Amane Kanata against a blue mountain skyline](docs/images/banner.jpg)

# Kanata VX9S Driver

An independent desktop driver for the **Fantech Kanata S VX9S** gaming mouse, written entirely in Rust. Remap all six buttons, record macros, tune DPI and preview RGB effects in one standalone app. It communicates directly with the mouse over USB, so you don't need the Fantech software.

**Pre-release.** Downloads will appear on the [Releases page](https://github.com/ryanistr/kanata-vx9s-driver/releases). No release has been published yet.

| Platform | Status |
| --- | --- |
| Windows x64 | Working development build · single executable |
| Linux | Planned |
| macOS | Not planned |

## Set up your mouse

Connect one VX9S, open the app and wait for **USB connected**. Choose one of four local profiles, make your changes and click **Apply**. The app reads the settings back from the mouse to verify the write. **Reload** reads the mouse again and discards pending device changes.

### Assign buttons

Click a button on the mouse illustration or its label to open the matching assignment menu. Give a side button a keyboard shortcut, a media control or a saved macro.

![Buttons tab with six clickable labels linked to the assignment list](docs/images/buttons.png)

### Record a macro

Choose **+ New**, start **Record**, then press **Esc** to stop. Select a step to edit the key or delay. Set playback to repeat a fixed number of times, toggle on and off, or run while held. Assign the macro in **Buttons** and click **Apply**.

![Macro editor showing the four key-down and key-up events for A and B](docs/images/macros.png)

### Tune each DPI stage

Choose which of the six stages the DPI button cycles through. Set each stage to a supported value between **200 and 7,200 DPI** and give it a color. The dots on each slider show exactly where it will snap.

![Advanced settings with six color-coded DPI stages and stepped controls](docs/images/advanced.png)

### Try lighting before applying

Explore **14 lighting modes**, including Comet Streak, Ambilight and Button Response. Adjust the palette, brightness, speed or direction where supported. In **Button Response**, click a label on the mouse to try that button's effect. The preview is a simulation; timing and colors can differ on the hardware.

![Comet Streak with a seven-color palette, brightness, speed, symmetry and direction](docs/images/lighting.png)

## Back up your settings

- **Import** and **Export** transfer the selected profile as JSON. A profile references macros; it doesn't contain the macro library.
- In **Macros → Manage library**, use DAT for re-import or TXT for a numbered, readable copy.
- For a full Windows backup, close the app and copy `%LOCALAPPDATA%\VX9S-Standalone\profiles.json`. It holds all four profiles and the macro library.

## Credits and license

The driver code is available under the [MIT License](LICENSE).

- Banner: [Amane Kanata](https://hololive.hololivepro.com/en/talents/amane-kanata/), [official portrait](https://hololive.hololivepro.com/wp-content/uploads/2024/07/Amane-Kanata_pr-img_01.png) cropped for the banner. Illustrator: **Oshioshio**. © COVER Corporation.
- Mouse preview: adapted from the [Fantech Kanata S VX9S product image](https://fantechworld.com/products/kanata-s-vx9s).

The portrait, product imagery and trademarks belong to their respective owners and are outside the code license. This is an independent community project, unaffiliated with Fantech or COVER Corporation.
