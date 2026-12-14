# VX9S Standalone

Run `dist\VX9S-Standalone.exe`. This single Windows executable includes the interface artwork, factory template, Python runtime and HID library. No Fantech installation, process, separate driver utility or mode selection is required. Connect one Kanata S VX9S. Click the USB indicator to reread the mouse.

* **Apply** writes changed settings directly, compares device readback and saves the active local profile. **Cancel** rereads the device. **Reset** stages defaults. The four profiles are PC-side presets in `%LOCALAPPDATA%\VX9S-Standalone\profiles.json`. Select a preset, then Apply. Export and Import use JSON.
* **Base:** six basic button functions. Extended assignments cannot be programmed yet.
* **Advanced:** six DPI stage values and enable flags. The blue number selects the stage being edited. Mouse sensitivity, wheel lines and double-click time use Windows settings, not mouse firmware.
* **Lighting:** Neon speed and LED Off for supported lighting states. Other effects are not decoded.
* **Macros:** local DAT recording, editing, import and export. Export before closing. Device assignment and playback are not implemented.

## Development

Windows Python 3.13 with Tk: `python -m pip install Pillow==12.1.1 hidapi==0.16.0 pyinstaller==6.22.3`. Start with `python app.py` or build using `.\build.ps1`.

`protocol.py` implements the device transport. VID:PID 30FA:1040, interface 1, usage FF01:1, eight-byte feature report ID 07. Blocks 08, 10 and 18 contain button, DPI and lighting settings. The app checks an initial snapshot, commits changed blocks and verifies readback. Tests on the connected mouse confirmed a local profile switch changed button 5, stage 6 and Neon speed, then restored the original blocks.

`bridge.py`, `trace.py`, `view.py`, and `live_test.py` are historical analysis tools for the original utility. They are excluded from the application. `evidence/legacy-notes.md` records earlier reverse engineering. Local evidence and skin folders can contain personal settings. Distribute only the standalone executable.
