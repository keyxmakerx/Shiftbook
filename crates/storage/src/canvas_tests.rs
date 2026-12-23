//! Tests for the Canvas layout against a real encrypted database.

use shiftbook_core::canvas::{Area, CardKind, MAX_COORD, MIN_AREA};
use shiftbook_core::ids::OwnerId;
use time::macros::date;
use uuid::Uuid;

use crate::canvas::pair;
use crate::db::{database_path, open_encrypted, test_dek};
use crate::fsutil::test_dir::TestDir;
use crate::test_rt::block_on;
use crate::SqliteStore;

async fn setup(dir: &TestDir) -> (SqliteStore, OwnerId, OwnerId) {
    let s = SqliteStore::new(
        open_encrypted(&database_path(dir.path()), &test_dek(8))
            .await
            .unwrap(),
    );
    let me = s.initialize_local_owner("Me").await.unwrap().id;
    let other = OwnerId::new();
    sqlx::query(
        "INSERT INTO users (id, display_name, created_at, updated_at) \
         VALUES ($1, 'Other', '2026-10-01T00:00:00Z', '2026-10-01T00:00:00Z')",
    )
    .bind(other.to_string())
    .execute(s.pool())
    .await
    .unwrap();
    (s, me, other)
}

#[test]
fn moving_cards_saves_spots_on_top() {
    let dir = TestDir::new("canvas");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        assert!(s.canvas_spots(me).await.unwrap().is_empty());
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        let first = s.move_card(me, CardKind::Note, a, 100, 200).await.unwrap();
        let second = s.move_card(me, CardKind::Entry, b, -40, 10).await.unwrap();
        assert!(second.z > first.z);

        // Moving again updates the same card and puts it back on top.
        let again = s.move_card(me, CardKind::Note, a, 300, 50).await.unwrap();
        assert!(again.z > second.z);
        let spots = s.canvas_spots(me).await.unwrap();
        assert_eq!(spots.len(), 2);
        assert_eq!(spots.last().unwrap().record_id, a);
        assert_eq!((spots[1].x, spots[1].y), (300, 50));

        // The same id as another kind is a different card; other owners see nothing.
        s.move_card(me, CardKind::Entry, a, 0, 0).await.unwrap();
        assert_eq!(s.canvas_spots(me).await.unwrap().len(), 3);
        assert!(s.canvas_spots(other).await.unwrap().is_empty());

        // Far-off spots are clamped.
        let far = s
            .move_card(me, CardKind::Tray, b, i32::MAX, i32::MIN)
            .await
            .unwrap();
        assert_eq!((far.x, far.y), (MAX_COORD, -MAX_COORD));
    });
}

#[test]
fn tray_between_and_tray_item() {
    let dir = TestDir::new("canvas-tray");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        s.tray_add(me, date!(2026 - 10 - 15), "INC0000001")
            .await
            .unwrap();
        let day = s
            .tray_add(me, date!(2026 - 10 - 19), "INC0000002")
            .await
            .unwrap();
        let list = s
            .tray_between(me, date!(2026 - 10 - 13), date!(2026 - 10 - 19))
            .await
            .unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].ticket_number, "INC0000001");
        assert!(s
            .tray_between(other, date!(2026 - 10 - 13), date!(2026 - 10 - 19))
            .await
            .unwrap()
            .is_empty());
        let id = day.items[0].id;
        assert_eq!(
            s.tray_item(me, id).await.unwrap().unwrap().ticket_number,
            "INC0000002"
        );
        assert!(s.tray_item(other, id).await.unwrap().is_none());
        s.tray_remove(me, id).await.unwrap();
        assert!(s.tray_item(me, id).await.unwrap().is_none());
    });
}

#[test]
fn project_areas_are_saved_per_project() {
    let dir = TestDir::new("canvas-areas");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let p = s
            .create_project(me, "Network refresh", None)
            .await
            .unwrap()
            .id;
        assert!(s.canvas_areas(me).await.unwrap().is_empty());
        let area = Area {
            x: 10,
            y: 20,
            w: 600,
            h: 400,
        };
        s.set_area(me, p, area).await.unwrap();
        // Moving again updates the same area; tiny sizes are kept sane.
        let small = s
            .set_area(
                me,
                p,
                Area {
                    x: 50,
                    y: 60,
                    w: 1,
                    h: 1,
                },
            )
            .await
            .unwrap();
        assert_eq!((small.area.w, small.area.h), MIN_AREA);
        let all = s.canvas_areas(me).await.unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].area.x, all[0].area.y), (50, 60));
        assert!(s.canvas_areas(other).await.unwrap().is_empty());
        // Someone else's project, or one that doesn't exist, has no area.
        assert!(s.set_area(other, p, area).await.is_err());
        s.remove_area(me, p).await.unwrap();
        assert!(s.canvas_areas(me).await.unwrap().is_empty());
        // And it can come back.
        s.set_area(me, p, area).await.unwrap();
        assert_eq!(s.canvas_areas(me).await.unwrap().len(), 1);
    });
}

#[test]
fn links_are_drawn_hidden_and_reset_in_either_order() {
    let dir = TestDir::new("canvas-links");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let a = (CardKind::Note, Uuid::now_v7());
        let b = (CardKind::Entry, Uuid::now_v7());
        s.set_link(me, a, b, true).await.unwrap();
        let links = s.canvas_links(me).await.unwrap();
        assert_eq!(links.len(), 1);
        assert!(links[0].drawn);
        assert_eq!((links[0].a, links[0].b), pair(a, b));
        // The same pair the other way round is the same link.
        s.set_link(me, b, a, false).await.unwrap();
        let links = s.canvas_links(me).await.unwrap();
        assert_eq!(links.len(), 1);
        assert!(!links[0].drawn);
        assert!(s.canvas_links(other).await.unwrap().is_empty());
        assert!(s.set_link(me, a, a, true).await.is_err(), "not to itself");
        s.reset_link(me, b, a).await.unwrap();
        assert!(s.canvas_links(me).await.unwrap().is_empty());
    });
}

#[test]
fn boxes_fold_up_and_labelled_boxes_are_kept() {
    let dir = TestDir::new("canvas-boxes");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let p = s.create_project(me, "SSL renewals", None).await.unwrap().id;
        let area = Area {
            x: 10,
            y: 20,
            w: 600,
            h: 400,
        };
        assert!(!s.set_area(me, p, area).await.unwrap().collapsed);
        s.set_area_collapsed(me, p, true).await.unwrap();
        // Moving a folded area keeps it folded.
        assert!(s.set_area(me, p, area).await.unwrap().collapsed);
        assert!(s.canvas_areas(me).await.unwrap()[0].collapsed);
        assert!(s.set_area_collapsed(other, p, false).await.is_err());

        let made = s
            .save_label(me, None, "  Waiting on vendors ", area, false)
            .await
            .unwrap();
        assert_eq!(made.label, "Waiting on vendors");
        let moved = Area { x: 300, ..area };
        s.save_label(me, Some(made.id), "Vendors", moved, true)
            .await
            .unwrap();
        let all = s.canvas_labels(me).await.unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(
            (all[0].label.as_str(), all[0].area.x, all[0].collapsed),
            ("Vendors", 300, true)
        );
        assert!(s.canvas_labels(other).await.unwrap().is_empty());
        assert!(s
            .save_label(other, Some(made.id), "Mine", area, false)
            .await
            .is_err());
        assert!(s.save_label(me, None, "   ", area, false).await.is_err());

        s.set_label_deleted(me, made.id, true).await.unwrap();
        assert!(s.canvas_labels(me).await.unwrap().is_empty());
        s.set_label_deleted(me, made.id, false).await.unwrap();
        assert_eq!(s.canvas_labels(me).await.unwrap().len(), 1);
    });
}

#[test]
fn cards_are_put_away_in_the_archive_together() {
    let dir = TestDir::new("canvas-archive");
    block_on(async {
        let (s, me, other) = setup(&dir).await;
        let (a, b, c) = (
            (CardKind::Entry, Uuid::now_v7()),
            (CardKind::Entry, Uuid::now_v7()),
            (CardKind::Entry, Uuid::now_v7()),
        );
        s.move_card(me, c.0, c.1, 10, 10).await.unwrap();
        s.archive_cards(me, &[a, b]).await.unwrap();
        let spots = s.canvas_spots(me).await.unwrap();
        let archived = |id: Uuid| spots.iter().any(|sp| sp.record_id == id && sp.archived);
        assert!(archived(a.1) && archived(b.1) && !archived(c.1));
        assert!(s.canvas_spots(other).await.unwrap().is_empty());
        s.unarchive_card(me, a, Some((40, 50))).await.unwrap();
        let back = s.canvas_spots(me).await.unwrap();
        let a_spot = back.iter().find(|sp| sp.record_id == a.1).unwrap();
        assert_eq!((a_spot.archived, a_spot.x, a_spot.y), (false, 40, 50));
        // With no spot given, the Desk places it as if it had never been moved.
        s.unarchive_card(me, b, None).await.unwrap();
        let back = s.canvas_spots(me).await.unwrap();
        assert!(back.iter().all(|sp| sp.record_id != b.1));
    });
}

/// A canvas row as it was before migration 27.
async fn old_row(
    s: &SqliteStore,
    me: OwnerId,
    card: (&str, Uuid),
    spot: (i64, i64, i64),
    stack: Option<Uuid>,
    drawer: Option<String>,
) {
    sqlx::query(
        "INSERT INTO canvas_cards (id, owner_id, record_kind, record_id, x, y, z, stack_id, \
         drawer, created_at, updated_at, deleted_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, '2026-12-01T00:00:00Z', \
         '2026-12-01T00:00:00Z', NULL)",
    )
    .bind(Uuid::now_v7().to_string())
    .bind(me.to_string())
    .bind(card.0)
    .bind(card.1.to_string())
    .bind(spot.0)
    .bind(spot.1)
    .bind(spot.2)
    .bind(stack.map(|s| s.to_string()))
    .bind(drawer)
    .execute(s.pool())
    .await
    .unwrap();
}

async fn put_back(s: &SqliteStore) {
    let mut conn = s.pool().acquire().await.unwrap();
    crate::archive::put_back_old_layout(&mut conn)
        .await
        .unwrap();
}

/// What was in a hand-made pile or a drawer is on the Desk or in the Archive afterwards
/// (migration 27), and doing it again changes nothing.
#[test]
fn old_piles_and_drawers_are_put_back() {
    let dir = TestDir::new("canvas-old-layout");
    block_on(async {
        let (s, me, _) = setup(&dir).await;
        let day = date!(2026 - 12 - 01);
        s.tray_add(me, day, "INC0000001").await.unwrap();
        s.tray_add(me, day, "INC0000002").await.unwrap();
        let tray = s.tray_add(me, day, "INC0000003").await.unwrap().items;
        for (i, item) in tray.iter().enumerate() {
            s.tray_set_done(me, item.id, i == 2).await.unwrap();
        }
        let ticket = |i: usize| ("tray", *tray[i].id.as_uuid());
        let project = s.create_project(me, "Network", None).await.unwrap().id;
        let (pile, folder, gone) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        let when = "2026-12-01T00:00:00Z";
        sqlx::query(
            "INSERT INTO canvas_stacks (id, owner_id, name, x, y, created_at, updated_at) \
             VALUES ($1, $2, 'Printers', 300, 200, $3, $3)",
        )
        .bind(pile.to_string())
        .bind(me.to_string())
        .bind(when)
        .execute(s.pool())
        .await
        .unwrap();
        for (id, deleted) in [(folder, None), (gone, Some(when))] {
            sqlx::query(
                "INSERT INTO canvas_folders (id, owner_id, name, created_at, updated_at, \
                 deleted_at) VALUES ($1, $2, 'Reference', $3, $3, $4)",
            )
            .bind(id.to_string())
            .bind(me.to_string())
            .bind(when)
            .bind(deleted)
            .execute(s.pool())
            .await
            .unwrap();
        }
        let in_folder = || Some(format!("folder:{folder}"));
        let in_project = || Some(format!("project:{project}"));
        let new = Uuid::now_v7;
        let (top, bottom, loose, filed, kept, away) = (
            ("note", new()),
            ("entry", new()),
            ("entry", new()),
            ("entry", new()),
            ("entry", new()),
            ("entry", new()),
        );
        let note = ("note", new());
        old_row(&s, me, top, (300, 200, 9), Some(pile), None).await;
        old_row(&s, me, bottom, (300, 200, 4), Some(pile), None).await;
        old_row(&s, me, loose, (7, 8, 1), None, None).await;
        old_row(&s, me, filed, (0, 0, 2), None, in_project()).await;
        old_row(&s, me, note, (0, 0, 3), None, in_folder()).await;
        old_row(&s, me, ticket(0), (50, 60, 5), None, in_folder()).await;
        old_row(&s, me, ticket(1), (50, 60, 6), None, in_project()).await;
        old_row(&s, me, ticket(2), (50, 60, 7), None, in_project()).await;
        let removed = Some(format!("folder:{gone}"));
        old_row(&s, me, kept, (90, 90, 8), None, removed).await;
        old_row(&s, me, away, (1, 1, 10), None, Some("archive".into())).await;

        put_back(&s).await;
        let spots = s.canvas_spots(me).await.unwrap();
        let at = |card: (&str, Uuid)| {
            spots
                .iter()
                .find(|sp| sp.record_id == card.1)
                .map(|sp| (sp.x, sp.y, sp.archived))
        };
        // The pile comes apart from where it was, bottom card first.
        assert_eq!(at(bottom), Some((300, 200, false)));
        assert_eq!(at(top), Some((328, 228, false)));
        assert_eq!(at(loose), Some((7, 8, false)));
        // Finished things in a drawer are archived; open tickets are back, in a
        // row below every card that was moved.
        assert!(at(filed).unwrap().2);
        assert!(at(ticket(2)).unwrap().2);
        assert_eq!(at(ticket(0)), Some((40, 372, false)));
        assert_eq!(at(ticket(1)), Some((284, 372, false)));
        // A note is back with no spot of its own, so the Desk finds it a free one.
        assert_eq!(at(note), None);
        // Its folder was removed before, so it was on the Desk already.
        assert_eq!(at(kept), Some((90, 90, false)));
        assert!(at(away).unwrap().2);

        put_back(&s).await;
        assert_eq!(s.canvas_spots(me).await.unwrap(), spots);
    });
}

/// Inbox scraps from before round 26 (or an older backup or sync file) become jots, with their
/// words, their place on the Desk and their links.
#[test]
fn scraps_become_jots_where_they_were() {
    use shiftbook_core::notes::NoteKind;
    let dir = TestDir::new("canvas-scraps");
    block_on(async {
        let (s, me, _) = setup(&dir).await;
        let old = "2026-01-05T09:00:00Z";
        let (live, gone, ticket) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        let long = format!("Ask facilities about the second PDU {}", "word ".repeat(60));
        let mut conn = s.pool.acquire().await.unwrap();
        for (id, text, deleted) in [(live, long.as_str(), None), (gone, "removed", Some(old))] {
            sqlx::query(
                "INSERT INTO inbox_items (id, owner_id, text, created_at, updated_at, deleted_at) \
                 VALUES ($1, $2, $3, $4, $4, $5)",
            )
            .bind(id.to_string())
            .bind(me.to_string())
            .bind(text)
            .bind(old)
            .bind(deleted)
            .execute(&mut *conn)
            .await
            .unwrap();
        }
        sqlx::query(
            "INSERT INTO canvas_cards (id, owner_id, record_kind, record_id, x, y, z, \
             created_at, updated_at) VALUES ('spot', $1, 'inbox', $2, 120, -40, 3, $3, $3)",
        )
        .bind(me.to_string())
        .bind(live.to_string())
        .bind(old)
        .execute(&mut *conn)
        .await
        .unwrap();
        // "inbox" sorts before "tray" and so does "note", but not before "entry": use both.
        let entry = Uuid::now_v7();
        for (link, a, b) in [
            ("l1", ("inbox", live), ("tray", ticket)),
            ("l2", ("entry", entry), ("inbox", live)),
        ] {
            sqlx::query(
                "INSERT INTO canvas_links (id, owner_id, a_kind, a_id, b_kind, b_id, drawn, \
                 created_at, updated_at) VALUES ($1, $2, $3, $4, $5, $6, 1, $7, $7)",
            )
            .bind(link)
            .bind(me.to_string())
            .bind(a.0)
            .bind(a.1.to_string())
            .bind(b.0)
            .bind(b.1.to_string())
            .bind(old)
            .execute(&mut *conn)
            .await
            .unwrap();
        }

        // Twice, as on each unlock: the second time there is nothing left to do.
        for _ in 0..2 {
            crate::scraps::scraps_to_jots(&mut conn, me).await.unwrap();
        }
        drop(conn);
        let notes = s.list_notes(me, true).await.unwrap();
        assert_eq!(notes.len(), 1);
        let jot = &notes[0];
        assert_eq!(*jot.id.as_uuid(), live);
        assert_eq!(jot.kind, NoteKind::Jot);
        assert_eq!(jot.body, long);
        assert!(jot.title.starts_with("Ask facilities"));
        // Made when the scrap was, but counted as changed at the move, so it isn't archived.
        assert_eq!(jot.created_at.date(), date!(2026 - 01 - 05));
        assert_eq!(jot.updated_at.date(), date!(2026 - 12 - 23));
        let spots = s.canvas_spots(me).await.unwrap();
        assert_eq!(spots.len(), 1);
        assert_eq!((spots[0].kind, spots[0].record_id), (CardKind::Note, live));
        assert_eq!((spots[0].x, spots[0].y), (120, -40));
        let links = s.canvas_links(me).await.unwrap();
        for other in [(CardKind::Tray, ticket), (CardKind::Entry, entry)] {
            let (a, b) = crate::canvas::pair((CardKind::Note, live), other);
            assert!(links.iter().any(|l| l.a == a && l.b == b && l.drawn));
        }

        // A jot removed since doesn't come back when the scrap turns up again in a sync.
        s.set_note_deleted(me, jot.id, true).await.unwrap();
        let mut conn = s.pool.acquire().await.unwrap();
        sqlx::query("UPDATE inbox_items SET deleted_at = NULL WHERE id = $1")
            .bind(live.to_string())
            .execute(&mut *conn)
            .await
            .unwrap();
        crate::scraps::scraps_to_jots(&mut conn, me).await.unwrap();
        drop(conn);
        assert!(s.list_notes(me, true).await.unwrap().is_empty());
    });
}
