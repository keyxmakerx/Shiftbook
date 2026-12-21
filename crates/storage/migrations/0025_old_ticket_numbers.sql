-- A ticket can change number (round 22): a change is cancelled and raised again, and its
-- notepad and MOP go with it. The numbers it had before, one per line, oldest first, so
-- they can still be copied and found. Numbered 25 to leave 22 to 24 to the migrations in
-- flight on another branch. Same conventions as 0001: runs on SQLite and Postgres.
ALTER TABLE items ADD COLUMN old_numbers TEXT NOT NULL DEFAULT '';
