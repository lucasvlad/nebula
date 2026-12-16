//! App asset source: GPUI Kit's default component icons plus the extra Lucide
//! icons Nebula uses. Add an icon to `NebulaIcons` before using it, or it
//! renders blank.

use std::borrow::Cow;

use gpui_kit::assets::icon_assets;
use gpui_kit::*;

icon_assets!(NebulaIcons, [Activity, FolderSync, Laptop, Orbit]);

pub struct AppAssets;

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = NebulaIcons.load(path)? {
            return Ok(Some(bytes));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = gpui_kit::assets::Assets.list(path)?;
        paths.extend(NebulaIcons.list(path)?);
        paths.sort();
        paths.dedup();
        Ok(paths)
    }
}
