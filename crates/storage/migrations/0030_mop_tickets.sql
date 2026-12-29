-- One MOP for several tickets. A MOP's main ticket is `mop_runs.item_id`; each other ticket it
-- covers has a row here. There is still one run: one status, one change window, one set of
-- ticks, shown on every ticket. Same conventions as 0001.
CREATE TABLE mop_tickets (
    id         TEXT PRIMARY KEY NOT NULL,
    owner_id   TEXT NOT NULL REFERENCES users (id),
    mop_id     TEXT NOT NULL REFERENCES mop_runs (id),
    item_id    TEXT NOT NULL REFERENCES items (id),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);
CREATE UNIQUE INDEX ux_mop_tickets ON mop_tickets (mop_id, item_id);
CREATE INDEX ix_mop_tickets_item ON mop_tickets (owner_id, item_id);
