//! No-login start (fork only). A logged-out user goes straight to the terminal on every start,
//! also on the first start. Upstream shows the onboarding steps and an account screen first.
//!
//! The user can still sign in later from the app. To get the upstream start back, make the file
//! `~/.config/warp-fork/show-login`.

use std::path::Path;

#[cfg(test)]
#[path = "no_login_tests.rs"]
mod tests;

/// When this file exists, the app starts with the upstream onboarding and login. Relative to the
/// home folder.
pub const SHOW_LOGIN_FILE: &str = ".config/warp-fork/show-login";

/// True when a logged-out start must skip the onboarding and the login screen.
pub fn skip_login_screen() -> bool {
    skip_login_screen_for(dirs::home_dir().as_deref())
}

fn skip_login_screen_for(home: Option<&Path>) -> bool {
    match home {
        Some(home) => !home.join(SHOW_LOGIN_FILE).exists(),
        None => true,
    }
}
