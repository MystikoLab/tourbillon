//! Actions to open the pref panes inside settings

use std::path::Path;

use objc2::AnyThread;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSString, NSURL};

use crate::{
    actions::{Actions, PREFPANES_ACTION_ID},
    icon::{Icon, SFSymbolConfiguration},
};

/// A Prefpane that can be opened
#[derive(Debug)]
pub struct PrefPane {
    name: String,
    symbol_name: String,
    url: String,
}

const APPEX_DIRECTORY: &str = "/System/Library/ExtensionKit/Extensions";

const SETTINGS_POINT: &str = "com.apple.Settings.extension.ui";

impl Actions for PrefPane {
    fn call_action(&self) {
        NSWorkspace::sharedWorkspace().openURL(
            &NSURL::initWithString(NSURL::alloc(), &NSString::from_str(&self.url)).unwrap(),
        );
    }

    fn index_for_action(&self) -> crate::index::RawIndex<'_> {
        crate::index::RawIndex {
            name: &self.name,
            alternate_names: &[],
            action_id: self.action_id(),
        }
    }

    fn action_id(&self) -> &str {
        PREFPANES_ACTION_ID
    }

    fn icon(&self) -> Option<crate::icon::Icon> {
        Some(Icon::SFSymbol(SFSymbolConfiguration::new(
            self.symbol_name.clone(),
        )))
    }
}

impl PrefPane {
    /// Helper function to create a pane that lives inside system settings
    pub fn pane(name: String, symbol_name: String, identifier: &str) -> PrefPane {
        PrefPane {
            name,
            symbol_name,
            url: format!("x-apple.systempreferences:{identifier}"),
        }
    }

    /// The list of all pref panes
    pub fn index() -> Option<Vec<Box<PrefPane>>> {
        use std::fs;

        let mut panes = vec![];

        let appex_iter = fs::read_dir(APPEX_DIRECTORY).ok()?.filter_map(|x| x.ok());

        for entry in appex_iter {
            if let Some(pane) = PrefPane::pane_from_appex(&entry.path()) {
                panes.push(Box::new(pane));
            }
        }

        Some(panes)
    }

    fn pane_from_appex(appex_path: &Path) -> Option<PrefPane> {
        let appex_info = plist::Value::from_file(appex_path.join("Contents/Info.plist"))
            .ok()?
            .into_dictionary()?;

        appex_info
            .get("EXAppExtensionAttributes")?
            .as_dictionary()?
            .get("EXExtensionPointIdentifier")
            .filter(|x| x.as_string() == Some(SETTINGS_POINT))?;

        let app_url = appex_info.get("CFBundleIdentifier")?.as_string()?;

        let app_icon_sf_symbol_name = appex_info
            .get("CFBundleIcons")?
            .as_dictionary()?
            .get("ISGraphicIconConfiguration")?
            .as_dictionary()?
            .get("ISSymbolName")?
            .as_string()?;

        let pane_display_name = appex_info
            .get("CFBundleDisplayName")
            .and_then(|x| x.as_string());

        let pane_raw_name = appex_info.get("CFBundleName").and_then(|x| x.as_string());

        let pane_name = pane_display_name.unwrap_or(pane_raw_name?);

        Some(PrefPane::pane(
            pane_name.to_string(),
            app_icon_sf_symbol_name.to_string(),
            app_url,
        ))
    }
}
