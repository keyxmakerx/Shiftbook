//! Typing that must not be lost (round 28): when a save would write over newer text, and the
//! drafts kept for typing that isn't saved anywhere yet (a half-written jot, a line in Log
//! work, a notepad too long to save). Drafts live in the encrypted data file, so they last
//! through a lock.

use crate::error::CoreError;

/// Longest draft kept. Far above what a note takes, so text too long to save is still kept.
pub const MAX_DRAFT_CHARS: usize = 2_000_000;
/// Longest name of the place a draft belongs to, such as `note:<id>` or `box:jot`.
pub const MAX_PLACE_CHARS: usize = 120;
/// Longest title kept with a draft; a longer one is cut.
pub const MAX_DRAFT_TITLE_CHARS: usize = 200;

/// True when saving `new` would write over words the screen never showed: the screen started
/// from `was`, but `stored` says something else by now. Blank space around the text doesn't
/// count (saving trims it), and neither does a change to exactly what is being saved.
pub fn newer_text(was: &str, stored: &str, new: &str) -> bool {
    stored.trim() != was.trim() && stored.trim() != new.trim()
}

/// Check a draft before it is kept; returns the title as it is stored.
pub fn check_draft(place: &str, title: &str, body: &str) -> Result<String, CoreError> {
    if place.trim().is_empty() {
        return Err(CoreError::Required { field: "Place" });
    }
    for (field, text, max) in [
        ("Place", place, MAX_PLACE_CHARS),
        ("Draft", body, MAX_DRAFT_CHARS),
    ] {
        if text.chars().count() > max {
            return Err(CoreError::TooLong { field, max });
        }
    }
    Ok(title.trim().chars().take(MAX_DRAFT_TITLE_CHARS).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newer_text_is_only_words_not_seen() {
        assert!(newer_text("one", "one two", "one three"));
        // Nothing else wrote it, or only spaces and blank lines differ.
        assert!(!newer_text("one", "one", "one three"));
        assert!(!newer_text("one\n\n", "one", "one three"));
        // Somewhere else already saved the same words.
        assert!(!newer_text("one", "one three", "one three\n"));
        // Emptied somewhere else counts as a change.
        assert!(newer_text("one", "", "one three"));
    }

    #[test]
    fn drafts_are_checked() {
        assert_eq!(check_draft("box:jot", " Hello ", "x").unwrap(), "Hello");
        assert_eq!(
            check_draft("box:jot", &"t".repeat(500), "x").unwrap().len(),
            MAX_DRAFT_TITLE_CHARS
        );
        assert!(check_draft(" ", "", "x").is_err());
        assert!(check_draft(&"p".repeat(MAX_PLACE_CHARS + 1), "", "x").is_err());
        assert!(check_draft("box:jot", "", &"x".repeat(MAX_DRAFT_CHARS + 1)).is_err());
    }
}
