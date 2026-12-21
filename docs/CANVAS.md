# The Canvas ("Desk")

The Canvas is where the owner works most of the day: a free board of paper cards they arrange,
pile, file away and step into. It is the home view and is called **Desk**. The structured day
view (ring, Log work, entries, Done tickets, Notes) is used to start and end the day; it gets
another name (see DECISIONS.md, round 9).

This page collects every Canvas decision from the sign-off rounds so none is lost. Each item
names the round it came from. Nothing here is optional unless it says so.

## Principle: the same data, laid out freely (round 9)
- Cards are the app's real records: time entries, tray tickets, notes of every kind, Inbox
  scraps and, later, tasks. Changing a card changes the record; the day view, Timesheet, Notes
  and Find all see it.
- The only data the Canvas adds is layout: where each card sits, which board it is on, which
  stack it is in, and which links the owner drew or removed.
- Business rules stay in `crates/core` (layout rules, timeline order, auto-links, tidy); the
  layout lives in storage like any other record (id, owner_id, timestamps, soft delete).

## Working on the Canvas
- Everything the day view can do works here (round 9): Log work, Ctrl+Space capture and the
  Done tickets tray add cards; double-click a card to open its details; right-click any card,
  area or empty paper for the paper menu (round 5, round 6) with the fold-out animation.
- Double-click empty paper to start a jot right there.
- Pan by dragging empty paper or with Shift + scroll; zoom with the scroll wheel (round 14;
  it was Ctrl + scroll before), a pinch, the zoom buttons or
  "Fit everything" (round 4 pick; **Fit** since the daily-use review, 10 Nov, which zooms out
  no further than 80% so the cards stay readable). The Desk opens at 100% on today's cards
  (from today, still open, followed up for today or pinned): in the middle when they fit,
  otherwise from their top left corner.
- The bottom bar holds zoom, Fit and one **View** menu (daily-use review): Timeline, Show all
  link lines, Boards, Tidy into stacks and Clear old cards…. Right-click menus have about a
  dozen rows: times, days, projects, colours and drawers open in place under one row each, the
  rarer things are under More, and there is no ring of round icons beside the sheet.
- Today's hours stay in view (the top bar), so the Canvas never hides the day's total.
- Find flies to a card and lifts it.
- Undo for every move that changes data (project, filing, archive, delete).

## Shape and meaning
- **Project areas** (round 5): tinted regions, one per project. Dragging a card into an area
  gives it that project; dragging it out takes the project away (with Undo).
- **Links** (round 2, round 4): lines drawn automatically between cards that share a ticket, a
  project or distinctive words; any link can be removed, and the owner can draw their own.
  Since the daily-use review a card's lines show while you point at it; View → Show all link
  lines shows every line.
- **Timeline** (round 4): one choice (View → Timeline) lays everything out along a date line;
  "Back to my layout" puts every card exactly where it was. Switching never disturbs the owner's
  arrangement.

## Keeping it tidy (round 8)
- **Stacks:** drop a card on a card to make a pile with a count; click to fan it out; drag a
  card out to take it off; double-click the name to rename it. **Tidy into stacks** piles loose
  cards by project.
- **Drawers:** a cabinet down the side, one drawer per project plus the owner's own folders.
  Drop a card or a pile on a drawer and it leaves the desk. Filed things stay in Find and still
  count on the timesheet.
- **Boards inside boards:** any card can become a board with its own canvas. Inside, the paper
  takes the board's tint and breadcrumbs show where you are (Desk › Meetings › Weekly ops).
  Shiftbook makes Meetings (a board per meeting series), Daily notes and Projects; the owner
  makes any others. A List view shows the same board as a list.
- **Archive:** at the bottom of the tree. Archive by hand; Daily notes go there by themselves
  after 2 weeks. Archived things stay in Find; Bring back returns them where they were.

## Look and motion (round 4, round 5)
- Coloured paper with a light grain and soft edges; real colour per project; no tape, torn
  edges or tilted cards. A dashed coral outline marks a scrap still in the Inbox.
- Purposeful motion: cards lift when picked up, sheets fold out, boards zoom in from the card
  you opened. Reduced motion is respected.

## Later, on top of the Canvas
- The meeting canvas (round 7): topics as coloured areas on one sheet, topic tabs that glide,
  See all, open items carried to the next meeting.
- Pictures in notes with the markup editor (round 4).

## Build order
1. **C1 Foundation (built):** the layout store; Desk shows entries, tray tickets, notes and
   scraps as cards; drag, pan and zoom, Fit everything; double-click to open or to jot; paper
   menus; a side panel with today's hours, Log work, "Where was I?", Done tickets and the
   wrap-up; the tab rename (Desk, Day, Timesheet, Notes, Settings on keys 1 to 5; round 23 moved Day into the side panel).
   Which records show: entries and Done tickets from the last 7 days (Settings → Look → The
   Desk: 1, 3, 7 or 14 days, round 15), plus older ones the owner moved while they're pinned
   or were moved within those days (or always, if "Cards I moved leave after the same time
   too" is off); every live note and Inbox scrap, except wiki pages, templates and a MOP on a
   ticket (daily-use review, 10 Nov: those live in the wiki, and a ticket's MOP is the chip on
   its card; `shows_on_desk` in `crates/core/src/notes.rs`). The day's "Tickets" roll-up entry is
   not a card (its tickets are). Cards nobody moved are placed in rows from the top left, around
   the moved ones, in the order they first showed (the same work keeps its oldest), so a new
   card takes the next free spot instead of moving the rest along (daily-use review; it was
   newest first).
2. **C2 Meaning (built):** project areas (right-click empty paper → Project area here; drag
   the name to move the area with its cards, the corner to resize; drop a card in to give it the
   project, drag it out of its own project's area to take the project away, both with Undo);
   links (automatic for a shared ticket, also one written in a note, and for two cards that
   share two or more specific words no other card uses (five letters or more, and not on core's
   list of everyday words), at most one word link per card; dashed for words, solid for tickets;
   click a line to remove it; "Link to another card" on any card draws one; lines show for the
   card you point at, and View → Show all link lines shows them all); the timeline (a column per day, oldest left, wrapping after 5 cards; Back
   to my layout restores the view; cards can't be dragged while it shows).
   **Boxes and the toolbox (built, round 12):** a toolbox down the left of the Desk (fold it
   away with its arrow) with Move (drag paper to pan), Select (drag around cards; dragging one
   moves them all; Box these puts a box around them) and Box (drag to draw a box). Shift + drag
   on empty paper draws a box with any tool. A new box asks what it is: a project (the cards inside get it,
   with one Undo; a project that already has a box moves it here), a new project, or Just a
   label (a plain dashed box that only groups cards; double-click its name to rename it).
   Every box folds up (▴ on its name) to its name and a count; the count is grey when nothing
   is waiting, blue when something is from today and orange when a ticket is still open or
   something is brought up. Folded cards and their links hide until it opens again.
   **Lining up (built, round 15):** Shift + drag a card and it pulls into line, with red
   guide lines like a drawing app's smart guides: onto another card's or pile's edge, onto a
   drawn box's inside edges (24 in from the sides, 36 below the top for the name tab) or its
   middle, or evenly spaced with the cards in its row or column (the usual 24 gap, a gap two of
   them already have, or halfway between two). It pulls within 12 screen pixels; pressing or
   letting go of Shift mid-drag switches it on or off. A lined-up card never piles. With two or
   more cards selected, the selection bar adds **Line up: In a row, In a column, Tidy grid**
   (from the cards' top left, one Undo). The maths is `lineUpWith` and `lineUp` in
   `web/src/lib/canvasView.ts`, which only place cards and hold no rules about records.
3. **C3 Tidy (built):** **piles**: drop a card on a card (or on a pile) and they pile up
   with a count; click the pile to fan its cards out beside it, drag one away to take it off
   (a pile left with one card comes apart); drag the pile to move it; double-click its count
   to name it; right-click for Fan out, Rename, Take the pile apart and File in a drawer. A fanned pile (round 19) dims the rest of the Desk and lays its cards on a sheet with the pile's name, **Tick all tickets done** and **Put back** (Esc or a click on the Desk also puts it back); the cards slide out of the pile and sit close together. The pile's name and count sit along the bottom of its face. Several selected tickets can be ticked done from the selection bar too.
   **Tidy into stacks** (View menu) piles loose cards by project, two or more per project, with
   Undo.
   **Drawers**: the cabinet under the toolbox: the **Archive** first (round 15: **Archive**
   on an entry or done-ticket card, or **Clear old cards…** in the View menu for everything from
   before today, older than this week, or the cards picked; nothing is lost, and the Archive
   board has Back on the Desk), then one drawer per project plus folders you make (+ Folder). It stays folded until you drag a card or a pile, then slides out; drop on a
   drawer to file it off the Desk (a project's drawer also gives the cards that project), with
   Undo. Click a drawer to see what's in it, Open or Put back each thing; dropping a card or a
   pile on that open panel files it there too, and its title bar drags it out of the way
   (round 14); folders can be
   renamed or removed (their cards come back to the Desk, Undo files them again). Filed
   things stay in Find and count on the timesheet.
   **Same work, one card (round 14):** entries with the same title and project show as one
   card (the newest, with the total and the days); tray tickets with one of its numbers fold
   into its strip.
   **Entry tickets (round 14):** an entry's tickets fold into a strip on its card; click it
   for a box over the Desk with the entry and a card per ticket (tick, notepad, attach more).
   **Done today (round 14):** tickets ticked done today gather in one green **Done today**
   pile (ticking one done takes it off its spot unless it's filed); drag one out to keep it
   loose. Drag the pile to move it (its spot is the `desk.done_pile` preference); click to fan
   it out; right-click for See all done tickets and File in. Done tickets from before today
   leave the Desk; still-open ones stay.
4. **C4 Boards (built, round 12):** **Boards** (View menu on the Desk's bottom bar), Open full screen on a
   project's box, or ⤢ on a drawer opens a board full screen. The tree on the left shows every
   board: Projects (one per project), Meetings (one per meeting series, holding the notes
   titled "<series> · <day>"), Daily notes, each folder, and the Archive. The trail on top
   walks back up (Desk › Projects › a project); a project's board takes its colour. Three
   views: **Notebook** (its notes; one open to write in, saved as you type; New note makes a
   page for a project, Today's note for Daily, Today's meeting note for a series, a jot filed
   in a folder; a project also shows its hours in all, tickets still open and its latest
   entries and tickets), **Board** (its own canvas: cards keep their own spots here, apart
   from the Desk) and **List** (the boards inside, then its cards). Entries and tickets from
   the last 90 days show, notes always. The **Archive** lists archived notes with Bring back,
   and archived projects as boards (Bring back on the board). **Done tickets** lists every
   ticket ticked done in the last 90 days, newest first, with a filter box; Find searches
   tickets from the last two years. Daily notes now move to the
   Archive after 2 weeks without a change (or sooner if the notes setting is shorter).
   **Links** written in a note (http/https) show under it with Copy; opening them in the
   browser waits on a sign-off question (it needs a Tauri plugin). Esc goes back to the Desk.
5. **C5:** the meeting canvas.
