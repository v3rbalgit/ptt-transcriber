/// Default hotkey used in docs and early local testing.
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Shift+Space";

/// The first slice stays local-first so later backends can be added behind the
/// same typed boundary.
pub const DEFAULT_MODEL: &str = "base";

pub fn default_shortcut() -> String {
    DEFAULT_SHORTCUT.to_owned()
}

pub fn default_model() -> String {
    DEFAULT_MODEL.to_owned()
}

pub fn default_restore_clipboard() -> bool {
    true
}
