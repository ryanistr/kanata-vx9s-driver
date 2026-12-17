//! Embedded line icons used by the menus and the macro event editor.
//!
//! The SVG sources live in `assets/icons/`; the PNGs beside them are
//! rasterized at 2x and tinted at draw time so one texture serves every state.

use egui::{pos2, Color32, Context, Rect, TextureHandle, Ui};
use crate::load_texture;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Icon {
    Key, Mouse, Move, Dpi, Led, Delay,
    Tap, Down, Up, LeftClick, RightClick, MiddleClick,
    Plus, Remove, Undo, Copy, Folder, Pencil, FolderPlus, Trash, Import, Text, Database,
}

#[derive(Clone)]
pub(crate) struct Icons {
    key: TextureHandle,
    mouse: TextureHandle,
    mv: TextureHandle,
    dpi: TextureHandle,
    led: TextureHandle,
    delay: TextureHandle,
    tap: TextureHandle,
    down: TextureHandle,
    up: TextureHandle,
    left: TextureHandle,
    right: TextureHandle,
    middle: TextureHandle,
    plus: TextureHandle,
    remove: TextureHandle,
    undo: TextureHandle,
    copy: TextureHandle,
    folder: TextureHandle,
    pencil: TextureHandle,
    folder_plus: TextureHandle,
    trash: TextureHandle,
    import: TextureHandle,
    text: TextureHandle,
    database: TextureHandle,
}

impl Icons {
    pub(crate) fn new(ctx: &Context) -> Self {
        Self {
            key: load_texture(ctx, "icon.key", include_bytes!("../assets/icons/key.png")),
            mouse: load_texture(ctx, "icon.mouse", include_bytes!("../assets/icons/mouse.png")),
            mv: load_texture(ctx, "icon.move", include_bytes!("../assets/icons/move.png")),
            dpi: load_texture(ctx, "icon.dpi", include_bytes!("../assets/icons/dpi.png")),
            led: load_texture(ctx, "icon.led", include_bytes!("../assets/icons/led.png")),
            delay: load_texture(ctx, "icon.delay", include_bytes!("../assets/icons/delay.png")),
            tap: load_texture(ctx, "icon.tap", include_bytes!("../assets/icons/tap.png")),
            down: load_texture(ctx, "icon.down", include_bytes!("../assets/icons/down.png")),
            up: load_texture(ctx, "icon.up", include_bytes!("../assets/icons/up.png")),
            left: load_texture(ctx, "icon.mouse-left", include_bytes!("../assets/icons/mouse-left.png")),
            right: load_texture(ctx, "icon.mouse-right", include_bytes!("../assets/icons/mouse-right.png")),
            middle: load_texture(ctx, "icon.mouse-middle", include_bytes!("../assets/icons/mouse-middle.png")),
            plus: load_texture(ctx, "icon.plus", include_bytes!("../assets/icons/plus.png")),
            remove: load_texture(ctx, "icon.remove", include_bytes!("../assets/icons/remove.png")),
            undo: load_texture(ctx, "icon.undo", include_bytes!("../assets/icons/undo.png")),
            copy: load_texture(ctx, "icon.copy", include_bytes!("../assets/icons/copy.png")),
            folder: load_texture(ctx, "icon.folder", include_bytes!("../assets/icons/folder.png")),
            pencil: load_texture(ctx, "icon.pencil", include_bytes!("../assets/icons/pencil.png")),
            folder_plus: load_texture(ctx, "icon.folder-plus", include_bytes!("../assets/icons/folder-plus.png")),
            trash: load_texture(ctx, "icon.trash", include_bytes!("../assets/icons/trash.png")),
            import: load_texture(ctx, "icon.import", include_bytes!("../assets/icons/import.png")),
            text: load_texture(ctx, "icon.text", include_bytes!("../assets/icons/text.png")),
            database: load_texture(ctx, "icon.database", include_bytes!("../assets/icons/database.png")),
        }
    }

    fn texture(&self, icon: Icon) -> &TextureHandle {
        match icon {
            Icon::Key => &self.key,
            Icon::Mouse => &self.mouse,
            Icon::Move => &self.mv,
            Icon::Dpi => &self.dpi,
            Icon::Led => &self.led,
            Icon::Delay => &self.delay,
            Icon::Tap => &self.tap,
            Icon::Down => &self.down,
            Icon::Up => &self.up,
            Icon::LeftClick => &self.left,
            Icon::RightClick => &self.right,
            Icon::MiddleClick => &self.middle,
            Icon::Plus => &self.plus,
            Icon::Remove => &self.remove,
            Icon::Undo => &self.undo,
            Icon::Copy => &self.copy,
            Icon::Folder => &self.folder,
            Icon::Pencil => &self.pencil,
            Icon::FolderPlus => &self.folder_plus,
            Icon::Trash => &self.trash,
            Icon::Import => &self.import,
            Icon::Text => &self.text,
            Icon::Database => &self.database,
        }
    }

    /// Paint an icon into `r`, tinted with `tint`.
    pub(crate) fn paint(&self, ui: &Ui, r: Rect, icon: Icon, tint: Color32) {
        let uv = Rect::from_min_max(pos2(0., 0.), pos2(1., 1.));
        ui.painter().image(self.texture(icon).id(), r, uv, tint);
    }
}
