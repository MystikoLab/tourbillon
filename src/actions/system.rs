//! System Actions that a user may want to run
use std::ptr;

use objc2::{AnyThread, MainThreadMarker, msg_send, runtime::AnyObject};
use objc2_app_kit::NSApplication;
use objc2_foundation::{NSAppleScript, NSString};

use crate::actions::{Actions, SYSTEM_ACTION_ID};
use crate::icon::{Icon, SFSymbolConfiguration};
use crate::index::RawIndex;

/// All the possible system actions
pub enum SystemAction {
    /// Quit this app itself
    QuitSelf,
    /// Sleep the system
    Sleep,
    /// Shutdown the system
    Shutdown,
    /// Restart the system
    Restart,
    /// Log the user out
    Logout,
    /// Empty the trash
    EmptyTrash,
    /// Eject all the connected disks
    EjectAllDisks,
    /// Sleep all displays
    SleepAllDisplays,
}

impl SystemAction {
    /// Perform the system action
    pub fn perform(&self) {
        match self {
            SystemAction::QuitSelf => quit_self(),
            SystemAction::Shutdown => shutdown(),
            SystemAction::Sleep => sleep(),
            SystemAction::Restart => restart(),
            SystemAction::Logout => logout(),
            SystemAction::EmptyTrash => empty_trash(),
            SystemAction::EjectAllDisks => eject_all_disks(),
            SystemAction::SleepAllDisplays => sleep_all_displays(),
        }
    }

    /// What are the aliases that could be used to search for the system actions
    pub fn subnames(&self) -> &[&str] {
        match self {
            SystemAction::QuitSelf => &["quit", "exit"],
            SystemAction::Sleep => &["sleep", "slep"],
            SystemAction::Shutdown => &["shut", "down", "off", "turn", "shut down"],
            SystemAction::Restart => &["reboot", "off", "on", "re start", "re boot"],
            SystemAction::Logout => &["log", "out", "log out"],
            SystemAction::EmptyTrash => &["empty", "trash", "empty trash"],
            SystemAction::EjectAllDisks => &["eject", "all", "disks", "disk", "eject all disks"],
            SystemAction::SleepAllDisplays => {
                &["sleep all displays", "sleep", "displays", "all displays"]
            }
        }
    }

    /// What's the name for the system action
    pub fn name(&self) -> &str {
        match self {
            SystemAction::QuitSelf => "quit",
            SystemAction::Sleep => "sleep",
            SystemAction::Shutdown => "shutdown",
            SystemAction::Restart => "restart",
            SystemAction::Logout => "logout",
            SystemAction::EmptyTrash => "emptytrash",
            SystemAction::EjectAllDisks => "ejectalldisks",
            SystemAction::SleepAllDisplays => "sleepalldisplays",
        }
    }

    /// A list of all the system actions
    pub fn index() -> Vec<Box<SystemAction>> {
        vec![
            Box::new(SystemAction::Sleep),
            Box::new(SystemAction::QuitSelf),
            Box::new(SystemAction::Shutdown),
            Box::new(SystemAction::Restart),
            Box::new(SystemAction::Logout),
            Box::new(SystemAction::EmptyTrash),
            Box::new(SystemAction::EjectAllDisks),
            Box::new(SystemAction::SleepAllDisplays),
        ]
    }
}

fn sleep_all_displays() {
    std::process::Command::new("pmset").arg("displaysleepnow");
}

fn quit_self() {
    let app = NSApplication::sharedApplication(
        MainThreadMarker::new().expect("Quitting self must be called on the main thread"),
    );

    app.terminate(None);
}

fn sleep() {
    system_events_osascript("sleep");
}

fn shutdown() {
    system_events_osascript("shut down");
}

fn restart() {
    system_events_osascript("restart");
}

fn logout() {
    system_events_osascript("log out");
}

fn empty_trash() {
    finder_events_osascript("empty trash");
}

fn eject_all_disks() {
    finder_events_osascript("eject (every disk whose ejectable is true)");
}

fn system_events_osascript(action: &str) {
    let src = NSString::from_str(&format!("tell application \"System Events\" to {}", action));
    let script = NSAppleScript::initWithSource(NSAppleScript::alloc(), &src).unwrap();
    unsafe {
        let _: *mut AnyObject =
            msg_send![&script, executeAndReturnError: ptr::null_mut::<*mut AnyObject>()];
    }
}

fn finder_events_osascript(action: &str) {
    let src = NSString::from_str(&format!("tell application \"Finder\" to {}", action));
    let script = NSAppleScript::initWithSource(NSAppleScript::alloc(), &src).unwrap();
    unsafe {
        let _: *mut AnyObject =
            msg_send![&script, executeAndReturnError: ptr::null_mut::<*mut AnyObject>()];
    }
}

impl Actions for SystemAction {
    fn call_action(&self) {
        self.perform();
    }

    fn index_for_action(&self) -> RawIndex<'_> {
        RawIndex {
            name: self.name(),
            alternate_names: self.subnames(),
            action_id: self.action_id(),
        }
    }

    fn action_id(&self) -> &str {
        SYSTEM_ACTION_ID
    }

    fn icon(&self) -> Option<Icon> {
        let sf_symbol_name = match self {
            Self::QuitSelf => "x.circle",
            Self::Shutdown => "power",
            Self::Restart => "arrow.clockwise",
            Self::Sleep => "moon",
            Self::Logout => "rectangle.portrait.and.arrow.right",
            Self::EmptyTrash => "trash",
            Self::EjectAllDisks => "eject",
            Self::SleepAllDisplays => "display",
        };

        Some(Icon::SFSymbol(SFSymbolConfiguration::new(
            sf_symbol_name.to_string(),
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_subnames() {
        let system_actions = SystemAction::index();

        for action in system_actions {
            match *action {
                SystemAction::QuitSelf => {
                    assert_eq!(action.subnames().len(), 2);
                    assert_eq!(action.name(), "quit");
                }
                SystemAction::Sleep => {
                    assert_eq!(action.subnames().len(), 2);
                    assert_eq!(action.name(), "sleep");
                }
                SystemAction::Shutdown => {
                    assert_eq!(action.subnames().len(), 5);
                    assert_eq!(action.name(), "shutdown");
                }
                SystemAction::Restart => {
                    assert_eq!(action.subnames().len(), 5);
                    assert_eq!(action.name(), "restart");
                }
                SystemAction::Logout => {
                    assert_eq!(action.subnames().len(), 3);
                    assert_eq!(action.name(), "logout");
                }
                SystemAction::EmptyTrash => {
                    assert_eq!(action.subnames().len(), 3);
                    assert_eq!(action.name(), "emptytrash");
                }
                SystemAction::EjectAllDisks => {
                    assert_eq!(action.subnames().len(), 5);
                    assert_eq!(action.name(), "ejectalldisks");
                }
                SystemAction::SleepAllDisplays => {
                    assert_eq!(action.subnames().len(), 4);
                    assert_eq!(action.name(), "sleepalldisplays");
                }
            }
        }
    }
}
