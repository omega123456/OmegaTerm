use std::borrow::Cow;

use gpui::{App, AssetSource, SharedString};
use rust_embed::RustEmbed;

const ICON_PREFIX: &str = "omegaterm/";
const FONT_FILES: [&[u8]; 8] = [
    include_bytes!("../../../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Italic.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-Bold.ttf"),
    include_bytes!("../../../assets/fonts/JetBrainsMono-BoldItalic.ttf"),
    include_bytes!("../../../assets/fonts/Hack-Regular.ttf"),
    include_bytes!("../../../assets/fonts/Hack-Italic.ttf"),
    include_bytes!("../../../assets/fonts/Hack-Bold.ttf"),
    include_bytes!("../../../assets/fonts/Hack-BoldItalic.ttf"),
];

#[derive(RustEmbed)]
#[folder = "../../assets/icons"]
#[include = "*.svg"]
struct OwnIcons;

pub struct BundledAssets;

impl AssetSource for BundledAssets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let Some(icon_file) = path.strip_prefix(ICON_PREFIX) else {
            return gpui_kit_assets::Assets.load(path);
        };
        Ok(OwnIcons::get(icon_file).map(|icon| icon.data))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        let own_icons = OwnIcons::iter()
            .map(|icon_file| own_icon_path(&icon_file))
            .filter(|icon_path| icon_path.starts_with(path));
        let mut found = gpui_kit_assets::Assets.list(path)?;
        found.extend(own_icons);
        Ok(found)
    }
}

pub fn own_icon_path(icon_file: &str) -> SharedString {
    format!("{ICON_PREFIX}{icon_file}").into()
}

pub fn load_fonts(cx: &App) -> gpui::Result<()> {
    cx.text_system()
        .add_fonts(FONT_FILES.map(Cow::Borrowed).to_vec())
}
