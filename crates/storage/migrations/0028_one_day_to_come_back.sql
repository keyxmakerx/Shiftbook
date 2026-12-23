-- One "Come back on…" day per ticket (round 25). A ticket's follow-up day and its snooze are
-- now the same row in ticket_snoozes, and the ticket shows in the bell once that day comes.
-- Snoozes that ended before this only put the ticket back in the list, so they are retired
-- here: otherwise every old one would ring now. Days still ahead stay as they are. Follow-up
-- days on tickets move over in Rust (see crates/storage/src/comeback.rs), so that an older
-- backup or sync file brought in later is put right too.
UPDATE ticket_snoozes SET deleted_at = updated_at
WHERE deleted_at IS NULL AND wake_on < CAST(CURRENT_DATE AS TEXT);
