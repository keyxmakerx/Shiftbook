-- Finding an entry's tickets (the speed audit, 21 December 2026). Those lookups name the owner
-- and the entry; with only ix_tickets_entry and ix_tickets_number to choose from, SQLite picked
-- the owner's half of ix_tickets_number and read every ticket there is, for every card.
CREATE INDEX ix_tickets_owner_entry ON tickets (owner_id, time_entry_id);
