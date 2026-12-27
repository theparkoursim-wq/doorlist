//! Watches cameras and tells the people on your list from everyone else.
//!
//! Faces are only remembered for people on the list. Everyone else is compared
//! while they are in view, and then forgotten.
pub mod camera;
pub mod door;
pub mod fetch;
pub mod guard;
pub mod list;
pub mod see;

use std::path::PathBuf;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

/// Where the list, the cameras and the visits are kept: `DOORLIST_HOME`, or
/// `doorlist` in the user's folder.
pub fn home() -> PathBuf {
    if let Some(chosen) = std::env::var_os("DOORLIST_HOME") {
        return chosen.into();
    }
    let user = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    PathBuf::from(user).join("doorlist")
}
