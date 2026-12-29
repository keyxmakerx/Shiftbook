-- Typing that isn't saved anywhere yet (round 28), so a lock, a crash or a save that was refused
-- never loses it. One row per place: a box ("box:jot") or a record's notepad ("note:<id>").
-- `was` is the saved text the typing started from, to tell whether something newer was
-- written since. Rows are removed for good once the typing is saved, cleared or
-- thrown away; `deleted_at` is only there because every table has it.
CREATE TABLE drafts (
    id         TEXT PRIMARY KEY NOT NULL,
    owner_id   TEXT NOT NULL REFERENCES users (id),
    place      TEXT NOT NULL,
    title      TEXT NOT NULL,
    body       TEXT NOT NULL,
    was        TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);
CREATE UNIQUE INDEX ux_drafts_place ON drafts (owner_id, place);
