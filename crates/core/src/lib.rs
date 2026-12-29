//! Shiftbook core: domain models, validation and business rules.
//!
//! This crate is pure: no I/O, no storage, no Tauri imports. Every rule from
//! SPEC §4 lives here with its unit tests; the UI only displays the results.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod bell;
pub mod boards;
pub mod canvas;
pub mod capture;
pub mod change;
pub mod dates;
pub mod drafts;
pub mod error;
pub mod fields;
pub mod find;
pub mod group;
pub mod home;
pub mod hours;
pub mod ids;
pub mod items;
pub mod meetings;
pub mod minutes;
pub mod model;
pub mod mop;
pub mod nextup;
pub mod notes;
pub mod nudge;
pub mod pins;
pub mod prefs;
pub mod project;
pub mod quicklog;
pub mod quickunlock;
pub mod recurring;
pub mod reminder;
pub mod reshape;
pub mod responses;
pub mod resume;
pub mod ribbon;
pub mod samework;
pub mod search;
pub mod seed;
pub mod sheet;
pub mod standup;
pub mod task;
pub mod tickets;
pub mod timeoff;
pub mod timer;
pub mod timesheet;
pub mod todos;
pub mod tray;
pub mod ts_constants;
pub mod validate;
pub mod week;
pub mod wiki;
pub mod windows;
pub mod wipe;

pub use error::CoreError;
pub use minutes::Minutes;

/// The product name shown to the user.
pub fn app_name() -> &'static str {
    "Shiftbook"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_name_is_shiftbook() {
        assert_eq!(app_name(), "Shiftbook");
    }
}
