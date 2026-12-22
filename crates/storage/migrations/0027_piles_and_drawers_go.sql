-- Hand-made piles, project drawers and folders go (round 24, the feature audit). Nothing in
-- them is deleted: their cards go back on the Desk or into the Archive. canvas_cards.stack_id,
-- canvas_stacks and canvas_folders stay in the file, no longer read or written.
-- updated_at is left alone, so two devices that both upgrade still agree. Bringing in an older
-- backup or sync file runs this again (see archive.rs), so every step must be safe to repeat.

-- Piles come apart where they were, the way "Take the pile apart" laid them out: a short
-- cascade from the pile's spot, bottom card first.
UPDATE canvas_cards SET
    x = (SELECT s.x FROM canvas_stacks s WHERE s.id = canvas_cards.stack_id)
        + 28 * (SELECT COUNT(*) FROM canvas_cards o
                WHERE o.stack_id = canvas_cards.stack_id AND o.owner_id = canvas_cards.owner_id
                AND o.deleted_at IS NULL AND o.drawer IS NULL
                AND (o.z < canvas_cards.z OR (o.z = canvas_cards.z AND o.id < canvas_cards.id))),
    y = (SELECT s.y FROM canvas_stacks s WHERE s.id = canvas_cards.stack_id)
        + 28 * (SELECT COUNT(*) FROM canvas_cards o
                WHERE o.stack_id = canvas_cards.stack_id AND o.owner_id = canvas_cards.owner_id
                AND o.deleted_at IS NULL AND o.drawer IS NULL
                AND (o.z < canvas_cards.z OR (o.z = canvas_cards.z AND o.id < canvas_cards.id)))
WHERE deleted_at IS NULL AND drawer IS NULL AND stack_id IN (
    SELECT s.id FROM canvas_stacks s
    WHERE s.owner_id = canvas_cards.owner_id AND s.deleted_at IS NULL);

UPDATE canvas_cards SET stack_id = NULL WHERE stack_id IS NOT NULL;

UPDATE canvas_stacks SET deleted_at = updated_at WHERE deleted_at IS NULL;

-- A drawer whose project or folder was removed already shows its cards on the Desk.
UPDATE canvas_cards SET drawer = NULL
WHERE drawer <> 'archive'
AND NOT EXISTS (SELECT 1 FROM projects p WHERE p.owner_id = canvas_cards.owner_id
                AND p.deleted_at IS NULL AND canvas_cards.drawer = 'project:' || p.id)
AND NOT EXISTS (SELECT 1 FROM canvas_folders f WHERE f.owner_id = canvas_cards.owner_id
                AND f.deleted_at IS NULL AND canvas_cards.drawer = 'folder:' || f.id);

-- Finished things in a drawer (entries and done tickets) go to the Archive.
UPDATE canvas_cards SET drawer = 'archive'
WHERE deleted_at IS NULL AND drawer <> 'archive'
AND (record_kind = 'entry' OR (record_kind = 'tray' AND EXISTS (
    SELECT 1 FROM ticket_tray t WHERE t.id = canvas_cards.record_id AND t.done = TRUE)));

-- Notes and Inbox scraps in a drawer go back on the Desk. They give up the spot they had
-- before they were filed (something else may be there now), so the Desk finds each a free one.
UPDATE canvas_cards SET deleted_at = updated_at
WHERE deleted_at IS NULL AND drawer <> 'archive' AND record_kind IN ('note', 'inbox');

-- Open tickets in a drawer go back on the Desk too. They keep a spot of their own, because an
-- old ticket only shows with one: rows of five below every card that has been moved.
UPDATE canvas_cards SET
    x = 40 + 244 * ((SELECT COUNT(*) FROM canvas_cards o
                     WHERE o.owner_id = canvas_cards.owner_id AND o.deleted_at IS NULL
                     AND o.record_kind = 'tray' AND o.drawer <> 'archive'
                     AND o.id < canvas_cards.id) % 5),
    y = COALESCE((SELECT MAX(o.y) + 144 FROM canvas_cards o
                  WHERE o.owner_id = canvas_cards.owner_id AND o.deleted_at IS NULL
                  AND o.drawer IS NULL), 40)
        + 144 * ((SELECT COUNT(*) FROM canvas_cards o
                  WHERE o.owner_id = canvas_cards.owner_id AND o.deleted_at IS NULL
                  AND o.record_kind = 'tray' AND o.drawer <> 'archive'
                  AND o.id < canvas_cards.id) / 5)
WHERE deleted_at IS NULL AND record_kind = 'tray' AND drawer <> 'archive';

UPDATE canvas_cards SET drawer = NULL WHERE drawer IS NOT NULL AND drawer <> 'archive';

UPDATE canvas_folders SET deleted_at = updated_at WHERE deleted_at IS NULL;
