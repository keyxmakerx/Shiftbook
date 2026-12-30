# Decisions

Decisions made on the sign-off sheet (`tools/signoff/`), newest first.

## 30 Dec 2026 (no Mac check for now)
- **Changes are checked on Windows and Linux only, for now.** GitHub often has no free Mac, so the
  Mac check was cancelled without running and made good changes look broken. The owner asked to
  remove it. Releases still build the Mac app, which can wait for a free Mac in the same way, but
  the tests don't run on a Mac. To bring it back, add `macos-latest` to `ci.yml`.

## 29 Dec 2026 (files, several MOPs, several tickets)
The owner asked to drag a file onto the Attach a MOP window, and "what if I need to add multiple
MOPs and/or tickets?":
- **Text files dropped there, or picked with Choose files…, become that ticket's MOPs**, one each,
  named after the file, with their words exactly as they are. Dropping files anywhere else still
  copies them into the wiki (round 16). Word, PDF and rich text files are refused, with a reason.
- **A ticket can have several MOPs, and still has one card and one chip** (rounds 19 and 20 stand).
  The chip says how many and lists them; "Attach another MOP…" is in the same places as before.
- **One MOP can cover several tickets** (`mop_tickets`, migration 30): + Another ticket in its
  window. It is one MOP with one status, change window and set of ticks, shown on each ticket.
  Finishing it offers to tick each ticket done; its time goes on the ticket it was made for.

## Round 28 — 29 Dec 2026 (every screen keeps your words)
From the data safety audit (21 Dec); the owner approved "every screen keeps your words":
- **Notepads and notes all save one way** (`web/src/lib/typing.svelte.ts`): a moment after typing
  stops, on leaving the box, and before a lock or a close. "Saved" shows only once it is.
- **Undo puts back only what it changed.** A move, rename or merge that is undone leaves words
  written since then alone. Screens send only what changed, not the whole entry or note.
- **Newer words are never written over.** If a notepad was changed somewhere else meanwhile, it asks:
  Keep both, Keep mine, or Use the newer one. With no one there to ask (a lock, a closed window) it
  keeps both, the newer words first.
- **Half-written boxes come back after a lock or a crash:** a jot, Log work, the top box, ticket
  boxes, the wrap-up, lists, and the forms for projects, repeating things, responses and fields.
  Passwords, PINs and sync secrets are never kept.
- **Words that can't be saved** (too long, say) stay in the notepad with the reason. After a lock a
  bar offers Open it, Copy it or Throw it away.
- **A lock or a close waits for saves**, 5 seconds at most.
- Unsaved typing is kept in the encrypted data file (`drafts`), on this device only.

## Round 27 — 23 Dec 2026 (one place for projects)
The last merge from the feature audit (round 23), agreed the same way:
- **Settings → Projects is gone** (changes round 21). The Projects page adds, renames, colours and
  archives projects, and each card now has its timesheet code. A colour of your own is still in
  Settings → Look.
- **Open on a project's card shows its own page**, the full screen that was called its board: notes,
  hours this week and in all, open tickets, timesheet code, latest work, and Edit. Both pages use
  the same sums. "Projects" on that screen goes to the Projects page, not to a second list.
- **Boards have no canvas of their own any more** (changes round 12): Notebook and List stay. The
  audit named projects; meetings and Daily notes had the same layout, so it went there too. Only
  the arrangement is no longer shown. Every card, note and spot is still in the database
  (`board_cards`, unused).

## Round 26 — 23 Dec 2026 (Inbox scraps are jots)
From the feature audit (round 23), agreed the same way:
- **The Inbox is gone; a line saved from Capture is a jot** (changes rounds 1 and 15). Ctrl+Enter, or
  a line without hours, keeps it as a jot: on the Desk, in the Notes tab, and found by Find. A
  jot's menu has Log as entry, and everything else a note has.
- **Scraps already saved become jots**, with their words, date, place on the Desk and links. Removed ones stay removed. The same happens to an older backup or sync file
  (`storage::scraps`). The `inbox_items` table stays, unused, so those still fit.
- **Jots tidy themselves away, scraps didn't.** A jot nobody touches for 3 months goes to the
  Archive, with a week's warning. For moved scraps the 3 months start at the move.
- **Text shared to the phone app** is kept as a jot too, with its line breaks.

## Round 25 — 22 Dec 2026 (one "Come back on…")
From the feature audit (round 23), agreed the same way:
- **Follow up and Snooze are one thing, "Come back on…"** (changes rounds 15 and 21). Pick a day
  and the thing comes back then: in the bell, and first in Where was I?. The days offered are the
  same as before, and a day off moves to the next work day (Snooze used to land on it).
- **A still-open ticket has one day**, whichever day or entry it is picked from. Until then it waits
  out of "Still open from before", under "coming back later", and still counts as open. Bring back
  puts it in the list now. Before, a follow-up day left it in the list, and a snooze didn't tell you
  when it ended.
- **Working on it early** puts it back in the list, and the day still stands. Working on it on that
  day or later, ticking it done, or Done in the bell ends it (`shiftbook_core::tray::comes_back`).
  A done ticket no longer offers a day.
- **Entries, notes and pins** keep their own day, as before.
- **Days already set are kept.** A ticket that had several (snoozed, followed up, or on two cards)
  keeps the next one. Snoozes that had already ended don't ring. An older backup or sync file is
  put right the same way (migration `0028_one_day_to_come_back.sql`, `storage::comeback`).
- In Tickets, the Follow up tab is **Coming back**.

## Round 24 — 22 Dec 2026 (the timer, the Planner and the Desk's extra ways to sort go)
The cuts from the feature audit (round 23), agreed the same way:
- **The timer is gone** (changes rounds 7 and 15), and so are its tick on the helpers screen, its
  setting, and on the phone its notification, pull-down tile and icon shortcut. Logging and the +15m
  buttons do its job, and the owner had said they wouldn't use it.
- **No time is lost.** A timer paused by locking before the update is offered once after unlock:
  add the time to its entry (with or without the time away) or drop it. The offer stays until one
  is picked. The old on/off setting is ignored; a home screen's old timer shortcut just opens the
  app.
- **The Planner is dropped from the plans.** It was never built; the ribbon, Repeating and Follow
  up cover most of it.
- **The Desk's Timeline is gone** (changes round 4). The Timesheet and the ribbon show work by day.
- **Hand-made piles and Tidy into stacks are gone** (change round 8). A card dropped on another
  just lands there. Boxes group cards. The **Done today** pile stays, with fanning out.
- **Project drawers and folders are gone** (change rounds 8 and 12), and so are folder boards. The
  **Archive** stays, now a button of its own under the toolbox: drop a card on it, or click it to
  see inside. Undo after archiving puts done tickets back in the Done today pile.
- **Nothing in them is deleted.** On the first start after the update, a pile comes apart where it
  was; entries and done tickets from drawers go to the Archive; open tickets, notes and Inbox
  scraps go back on the Desk. Pile and folder names are no longer shown. The same happens when an
  older backup or sync file is brought in (migration `0027_piles_and_drawers_go.sql`).

## Round 23 — 21 Dec 2026 (fewer places: the feature audit)
A feature audit listed what to keep, merge and cut. The owner's answer in chat was "let's build
what you think is best", so these skipped the sign-off sheet. Built first:
- **One box to log in.** Log work and Capture take tickets too, and the Tickets tray's own paste
  box is gone (changes round 14's two boxes). A line with only tickets puts the time on the
  ticket's line for the day, adding to it if it is there, instead of making a "Ticket work" entry
  beside it. Several tickets share the time. Still entries: a line with words, a ticket already on
  one of the day's entries, a ticket whose earlier work has a name of its own, and a line with no
  time. The rule is `plan_quick_log` in core. Undo takes back exactly what was logged; before, Undo
  in Capture could delete an entry that the time was only added to.
- **Day is in the Desk's side panel** (changes round 9): hours against the day's target, Log work,
  Where was I?, one list of the day's work and tickets, Needs you, and the notes behind Show. A
  click in the ribbon opens that day in the panel, with the "Showing…" strip; going to another tab
  and back returns to today. The number keys are now 1 Desk, 2 Timesheet, 3 Notes, 4 Wiki,
  5 Organise. The phone app keeps Day.
- **Needs you** shows repeating things that are late or due today, and expiries from 7 days
  before (`on_desk_today`); earlier warnings stay in the bell. Then the first three tickets still
  open from before, with the rest behind Show.
- **Out of step before, now the same:** the Archive drawer and the full-screen Archive; the open
  tickets on a project's board and on the Projects page. Find opens Settings → Phone and computer.
  A custom field only offers places where it can be filled in. On a day with nothing logged the
  wrap-up waits under Log work.

Rounds 24 to 27 built the rest of the audit.

## Backups and restore — 21 Dec 2026 (from the data safety audit)
How the audit's backup part was built. Choices made while building:
- **Never start empty.** Only setup and a restore make a data file. A missing or damaged one brings
  up the backups on the unlock screen, after the right password.
- **The damaged file is kept**, renamed next to the new one, so nothing is lost by restoring.
- **No upgrade without a backup.** If the backup can't be saved, the update waits.
- **`vault.json.prev` is now used by itself** when `vault.json` is missing or empty. Before, it was
  for manual repair only. A file that was changed, rather than lost, is still refused.
- **Failures are said:** a failed automatic backup is the first line in the
  bell, on days off too.

## Asked in chat — 3 Dec 2026 (a ticket's number can change; click a number to copy it)
The owner asked for both directly in chat, so they skipped the sign-off sheet:
- **Change ticket number…** (right-click a ticket's chip or Desk card → More, or the title bar
  of its pop-out notepad), for a change that was cancelled and raised again. The notepad, MOPs,
  time and days stay with the ticket. Every copy of the number changes too: tray rows, tickets on
  entries, and the days' roll-ups. Whole mentions of the old number in its MOPs' titles and
  steps also change, and each MOP keeps its earlier version. A number that is already another
  ticket's is refused, and Undo puts the old number back.
  The rule is `old_numbers_after` / `swap_number` in core; storage is `renumber_ticket`.
- **The old number is kept**, quiet and out of the way: a small grey "was CHG…" under the new
  number on the Desk card, the pop-out and the MOP window, and after the chip in the tray, the
  entries and the Tickets page. Click it to copy the old number; the menus also have "Copy old
  number". Find matches old numbers too. Migration `0025_old_ticket_numbers.sql` (numbered 25
  to leave 22 to 24 to the open round 21 branch) adds `items.old_numbers`.
- **Click a ticket number to copy it, even while protected**: the number on a Desk card, in a
  pop-out's title bar and in the MOP window now copies on click, as the chips already did.

## Round 22 — 18 Nov 2026 (waiting for an answer)
One card, `r22-code-blocks` (`rounds/r22-code-blocks.json`): the owner's note on `r21-notepads`
drawn as a plan. Pasted command output becomes a fixed-width block inside a notepad, labelled
by itself with the kind of equipment (Cisco, Juniper, Linux, Windows); a notepad reads one way
and is typed in another. Not built until it is answered.

A second card, `r22-today-row` (`rounds/r22-today-row.json`): the Today row approved on
26 October (`r15-human-vanish`) against the 10 November change ("New cards don't shove the
rest", below). With a full Desk the next free spot is bottom right, often off the edge; a
Today row puts today's cards on top, and yesterday's join Earlier each morning. The rest of
`r15-human-vanish` is built; this piece waits for the answer.

## Round 21 — 18 Nov 2026 (quality-of-life audit)
Ten cards from running the real app (0.8.2) with made-up data (`rounds/r21-audit.json`). The
owner approved nine and changed one:
- **Find keeps what you type** (`r21-find`): the effect that resets the Find box when it opens
  read the typed text, so every keystroke emptied the box. It now runs only when the box
  opens (`web/src/lib/edge.ts`).
- **The 26 October approvals get built** (`r21-october`): `r15-human-vanish`,
  `r15-human-firstday` and the ten picks on `r15-qol-new` were approved then and never built
  or written down here. Everyday pieces first: logging to another day keeps you on today, no
  "nothing logged" dots before a first entry, hours as 45m and 1h 30m (the timesheet copy
  stays decimal), "+ New project…" in every project picker, then the ten ideas.
  How the everyday pieces were built (choices made while building):
  - *Stay on today:* logging to another day from Find never changes the day that shows; the
    message says where it went, with Show it and Undo. A strip under the ribbon names any
    other day the Desk or Day shows, with Back to today.
  - *First entry:* a day before the earliest entry there is never gets a dot on the ribbon
    or a "nothing logged" warning on the Timesheet (`mark_gaps`, `SheetContext.first_logged`).
  - *Hours:* 45m and 1h 30m everywhere; the Timesheet and the bell's timesheet line stay in
    decimal hours.
  - *Now card:* Carry on keeps the card as "Now" with when it started, time buttons, Other
    time… and Switch, and the rest of the list under it. It is not saved: after a lock,
    "Where was I?" comes back as before.
  - *Wrap-up on top:* at wrap-up time the card is first in the Desk's panel, the rest folds
    (Show them brings it back) and the bell has a dot and a line. Nothing folds while you are
    typing in it, or on a day with nothing logged yet.
  - *Esc keeps a jot:* a Desk jot with words in it is kept on Esc, with Undo.
  - *A few helpers:* one screen after "What's Shiftbook for?": wrap-up (ticked, 5 pm), timer,
    "I fill in a timesheet" and the days worked. Skip changes nothing.
  - *"I fill in a timesheet"* is a new setting (`timesheet.use`, Settings → Your day). It is
    **on** for a vault that never chose, so nothing disappears for anyone already using the
    Timesheet; the helpers screen starts with it unticked, as in the approved picture. Off
    hides the Timesheet tab, its settings, the "needs a code" count and the bell's reminder.
    Entries and codes are untouched.
  The ten ideas picked on 26 October (`r15-qol-new`), as each is built:
  - *To-dos in notepads:* a line that starts with ☐ (or `[]`, `[ ]`) is an open to-do and ☑
    (or `[x]`) a ticked one (`shiftbook_core::todos`). Typing `[]` at the start of a line
    makes the box, a click flips it, Enter carries the list on. They are plain characters in
    the text, so they copy, search and export like any other words. Cards show the open count;
    the bell has one line per card, for the entries the Desk shows and the tickets still open.
    Notes show the count on their card but are not in the bell: a note is somewhere to keep
    things, not a thing to finish.
  - *Ticket age:* a still-open ticket has been open since the earliest day it has an open
    row (ticking it done finishes every row, so a reopened ticket counts from the reopen).
    It says "open 6 days" in the tray and on its Desk card, nothing on its first day, and
    stands out in amber once the days reach the number in Settings → Your day
    (`tickets.stale_days`, 3 unless changed, 1 to 60). Tickets carried from earlier days are
    listed longest open first (`shiftbook_core::tray::open_ages`, `carried_open`).
  - *Several lines in Log work:* pasting text with more than one line opens a list, one
    entry per line (`shiftbook_core::capture::capture_lines`: blank lines dropped, a bullet,
    number or tick box in front taken off, 20 lines at a time). A line with a time in it
    keeps it; the others pick one, or a time button fills them all. Log all logs them in
    order with one Undo. "One entry instead" keeps the old behaviour (several tickets pasted
    on their own lines as one entry). It never asks "Add to …?": each line goes where a
    single line with no answer would.
  - *Snooze:* a still-open ticket can be snoozed until a later day (within a year), from
    its right-click menu in the tray or on the Desk. It is kept by ticket number in a new
    table (`ticket_snoozes`, migration 23), so it covers a ticket on an entry as well as one
    in the tray. Snoozed tickets sit under a "Snoozed (n)" fold with the day they come back
    and a Wake button. They still count as open everywhere else (the bell's count, the Desk
    card, the wrap-up). A ticket comes back on its day, and working on it after the snooze
    was made wakes it early (`shiftbook_core::tray::snoozed_until`).
  - *Split and merge:* Split in two… (an entry's menu, under More) asks for two names and
    how the time is shared; the first part keeps the tickets and the notepad, the second is a
    new entry on the same day under the same project unless another is picked. Merge puts
    one entry into another from the same day: the times add up, the notepads join with a
    blank line between, tickets the kept entry lacks move over, and the other entry goes.
    From the menu (Merge with, listing the day's other entries) or on the Desk with two
    entries selected (Merge these two; the one logged first keeps its name). The day's
    Tickets entry can do neither, since it comes from the tray. Rules in
    `shiftbook_core::reshape`; Undo restores both entries exactly (`unmerge_entries`).
  - *Time off for several days:* "Book several days off…" (a ribbon day's menu, or Find)
    asks for the first and last day and shows what gets booked before booking it. Every
    work day in between (a weekday with a daily target) that has nothing logged gets a
    "Holiday" entry with that day's usual hours; weekends and days already logged are
    skipped, never overwritten. At most 62 days in one go. "Book a holiday (8 h)" still
    books one day straight away, whatever is on it, with that weekday's hours (8 h when it
    has none). Each day off is marked in a new table (`days_off`, migration 24) that points
    at its entry, so deleting the entry or pressing Undo takes the mark away too. A day off
    is grey in the ribbon and the bell says nothing on it. Days still to come in the ribbon
    now have a menu, for booking them off and for "Not a day off after all". With a code
    picked under Settings → Timesheet → Default codes → Days off
    (`timesheet.time_off_code`), the entries are booked on it; without one they have no
    code, as before. Rules in `shiftbook_core::timeoff`.
  - *Today's note starts with the day:* a day's Daily note that doesn't exist yet opens
    already holding "Meetings" (the series that meet that weekday, with their times),
    "Brought up for today" (the same follow-ups the bell lists, as tick boxes that count as
    to-dos) and a "Notes" heading. Only for today, only the parts there is something for,
    and nothing at all on a day off. It is shown, not saved: the note is made the first
    time something is typed or ticked, so a day you never write on leaves no note behind.
    Two switches under Settings → Notes turn the meetings or the brought-up things off
    (`notes.daily_meetings`, `notes.daily_brought`, both on unless changed); the mock's
    editable template was left out, the two switches cover it. The Daily board's "Today's
    note" starts the same way. Rule in `shiftbook_core::notes::daily_start`.
  - *Ctrl+Tab jumps back:* a list of the last 8 things that were in front of you, newest
    first: a view you went to for itself, an entry (its details or slide-out), a ticket (its
    slide-out or window), a note in Notes or in a window, a wiki page. Holding Ctrl and
    pressing Tab shows it without the thing in front now, Tab and Shift+Tab move, letting
    go of Ctrl opens the marked one the way Find would (an entry comes back on its day with
    its slide-out open; something that still has a window gets its window back). Notes and
    the Wiki are stood for by the note or page open in them. Find's "Jump back to something
    you had open…" opens the same list to pick from without holding a key. Kept in memory
    only, emptied at each unlock, nothing stored. The shortcut sheet stays away while the
    list shows. Screen-side only (`web/src/lib/recent.ts`, `recent.svelte.ts`): no rule in
    core, since it is about what is on screen.
  - *The wrap-up is offered on the way out:* pressing Lock (the button, Ctrl+L or "Lock now")
    or closing the window after the wrap-up time asks "Wrap up before you go?" with today's
    hours against the day's target: Wrap up (stay, the card is on the Desk), Just lock or
    Just close, or Not today (puts the wrap-up away, then goes). Only with a wrap-up time
    set and passed, something on the day, not on a day off, not once the wrap-up is done or
    put off, and once a day (`shiftbook_core::nudge::leave_offer`). The idle and sleep
    locks never ask. Two new settings remember the day it was last closed and last offered
    (`day.wrapup_closed`, `day.wrapup_offered`), so both hold through the page reload a
    lock does and through a restart; before this, a finished wrap-up came back after
    unlocking. For the window: the page arms a one-shot guard while an offer is due, a held
    close uses it up (a second close always closes), locking clears it, and a close that
    can't reach the page goes through. macOS's Quit (⌘Q) is not held, only the window's
    close.
- **A MOP run closes the loop** (`r21-mop-finish`): going back to Ready clears the start
  time; Done asks first when steps aren't ticked; the run log carries the date and the finish
  time; marking Done offers to tick the ticket, log the time and copy the run log; a "what I
  saw" line under any step goes into the run log.
- **Notepads for command output** (`r21-notepads`): Ctrl+F finds inside the open notepad or
  MOP, and Ctrl+; drops in the time. Fixed-width is approved with a change the owner asked
  for in a note: it should apply to code blocks, labelled by the kind of equipment (Linux,
  Juniper, Cisco and so on) and filled in by itself where it can. That goes back on the sheet
  with a picture before it is built.
- **Tickets and projects join up** (`r21-ticket-project`): a ticket takes the project of the
  work it is logged on unless one was set by hand; rename, colour and archive sit on the
  Projects page as well as in Settings.
- **Saved responses when a ticket is ticked done** (`r21-close-response`): Copy a response
  next to Undo, with the ticket number filled in.
- **Ticket links open in the browser** (`r21-open-links`): approved, which settles the
  question left open on 25 October and replaces "No opener plugin" in SECURITY.md. The owner
  limited it in a note: only a ticket's own link and a vendor's portal link, set up per ticket
  prefix in Settings → Fields. Addresses typed in notes stay plain text.
- **Eight small fixes** (`r21-small`): real days in place of "Looking back" and "Ahead"; the
  bell's stale "Just finished" and its Done on things not yet due; Fit no longer slides cards
  under the toolbox; Settings no longer lights the Organise tab; Find puts exact words and
  ticket numbers first and shows the matching line; the version shows in Settings; "W…" in
  Due soon; the user guide catches up.
- **Order for the bigger pieces** (`r21-bigger`): export and import, pictures in notes,
  project due dates and estimates, a shortcut that works from any app, Word MOP import, then
  Planner and the meeting canvas. Each gets its own card with a picture first.
- **Backups stay as they are** (`r21-backups`, changed): the owner's note was "Just leave a
  local backup." No second folder, and nothing else from that card.

## Round 20 — 18 Nov 2026 (round 19's answers and notes, built)
Round 19's answers and notes (listed under round 19 below) were built and put on the sign-off
sheet as round 20 (`tools/signoff/rounds/r20.json`), five cards with before and after pictures
of the real app. The owner approved all five on 18 Nov:
- **+ MOP is off the front of Desk cards.** It stays in the ticket's slide-out, in right-click →
  More → Attach a MOP…, in Ctrl+Space, and everywhere else it showed. This changes round 18's
  "every open ticket shows + MOP" for Desk cards.
- **New cards start in view.** A row of cards nobody has moved is only as wide as the Desk is
  showing (`row_cards` in core: two across in the first window, five at most). When that is full
  the next card goes underneath and the Desk slides to it. Cards nobody has moved are laid out
  again when the Desk's width changes; a card the owner has moved never moves.
- **A ticket's notepad opens as a window you can move** on a double-click, not full screen (full
  screen is a button on the window). One click still opens it under the card. This replaces the
  30 Oct choice below.
- **Save as a file** is back at the bottom of the MOP window (it went with the MOP notebook in
  round 18). The file is offered under the MOP's name, and the app warns that it isn't locked.
- **A word line needs two shared words** (yes to "two words", then in chat: "auto connect on two
  shared words that are specific words, not like and but, etc"). Two cards get a word line when
  they share two or more specific words that no other card uses (`MIN_SHARED_WORDS` in core). A
  specific word has five letters or more and is not on core's list of everyday words
  (`EVERYDAY_WORDS`: because, really, looking, people, issue, request, day and month names…).
  One shared word no longer makes a line. Ticket lines and drawn lines are unchanged, and a
  card still gets one word line at most. This tightens the 30 Oct "word links stay on" below.

## Round 19 — 18 Nov 2026 (one card for a ticket and what's written about it)
The owner showed a Desk where one MOP had turned into a ticket card, a MOP card and a note
card, joined by lines. The MOP card was already gone (10 Nov, below). The rest was built in pull
request #78 and put on the sign-off sheet as round 19 (`tools/signoff/rounds/r19.json`), four
cards with before and after pictures. The owner approved all four on 18 Nov:
- **Put on a ticket:** right-click a jot, Daily or meeting note on the Desk and pick a ticket
  (the ones a line joins it to come first). The note's words go into that ticket's notepad,
  under what's there, the note moves to the archive, and the notepad opens under the ticket's
  card to show where they went. Undo puts both back. The rule is `note_into_notepad` in core.
- **A ticket card says when its notepad has more:** its first line, then "✎ 4 more lines in
  its notepad". The slide-out's notepad grows to show what's in it (up to about ten lines).
- **One notepad at a time on the Desk:** clicking a ticket's card used to open its notepad
  under the card and again under its row in the Tickets tray beside the Desk; typing in one
  could be saved over by the other. Now only the one you clicked opens.
- **A note card never says its title twice:** a jot's title is its first line, cut at 80
  letters; the line under it carries on from there instead of starting the same sentence again
  (Desk cards, boards and the Notes list).
- **Naming a MOP:** the MOP window has a **Name** box in view in Read, Edit and Run (it was an
  unmarked box that only Edit showed). A MOP that has been given a name shows it on its
  ticket's chip ("MOP · Ready · VPN client upgrade"); one still called "MOP for CHG…" doesn't
  repeat the ticket.

The owner's notes on those cards, and answers to the round's three questions. These were built
next and signed off as round 20, above:
- **A ticket's notepad opens as a movable window** ("make the default notepad the movable kind,
  not the full screen"): double-clicking a ticket's card opens its notepad as a window you can
  move, not one filling the screen. This replaces the 30 Oct choice below.
- **A downloaded MOP keeps its name** ("if I download it, it needs to keep that name too"): a
  MOP saved as a file is named after the MOP.
- **+ MOP comes off the front of Desk cards** (yes). It stays in the ticket's slide-out (Use a
  template), in right-click → More → Attach a MOP…, and in Ctrl+Space. A ticket with a MOP keeps
  its chip. This changes round 18's "every open ticket shows + MOP" for Desk cards.
- **New cards land inside the part of the Desk in view** (yes): a row of new cards is only as
  wide as the Desk is showing (rows were five wide; the first window shows fewer than three).
  Cards already placed don't move.
- **Lines from shared words** (yes to "tickets only", with the note "some shared stuff makes
  sense, like shared ticket, shared key word(s), but not every single one"): ticket lines stay.
  What should count as a shared keyword was asked again in round 20.

## Asked in chat — 12 Nov 2026 (review fixes)
No mockup needed:
- **A MOP put on a new ticket keeps a place on the Desk:** the 6 Nov promise below didn't
  hold (the Tickets list couldn't see a ticket on no day, so nothing was added). Putting the
  MOP on the ticket and putting the ticket on today's Tickets tray now happen in one step in
  storage (`link_mop`), so the ticket has a card and "Go to the ticket" finds it. Like any
  tray ticket it starts with 15 minutes.
- **Log work first in the Desk's side panel:** today's hours, Log work, Due soon, Where was
  I?, the Tickets tray, the wrap-up. Due soon and Where was I? used to sit above it and push
  it off the bottom of the window at the size the app opens at.

## Daily-use review — 10 Nov 2026 (shorter menus, quieter Desk)
The owner asked for a review of the whole app as someone using it every day, mindful that too
many buttons and circles get confusing. Of the review's 17 fixes the owner picked **Shorter
menus, quieter Desk** (fixes 7, 8, 9 and 17) to build first:
- **One card per thing:** wiki pages and templates no longer get a Desk card (they live in the
  wiki), and a MOP on a ticket shows only as the chip on that ticket's card. Jots, Daily and
  meeting notes, and a MOP not on a ticket yet, still do. Drawers and boards still show what's
  filed in them.
- **Right-click menus of about a dozen rows:** no ring of round icons beside any paper menu.
  Times, days, projects, colours, note kinds (**Kind ▾**, was Change to) and drawers fold into
  one row each that opens in place (▾, with what it's set to now in grey); the rarer things go
  under **More** (Move to the wiki… among them). One Archive
  per card: when a card has its own Archive row, File in a drawer doesn't offer the Archive too.
- **Desk tools bar:** zoom, the %, **Fit** and one **View** menu (Timeline, Show all link lines,
  Boards, Tidy into stacks, Clear old cards…). While the timeline shows, Back to my layout
  stays on the bar.
- **Link lines start hidden:** a card's lines show while you point at it; View → Show all link
  lines brings the rest back (faint, as in the 30 Oct look C).
- **Readable zoom:** the Desk opens at 100% on today's cards (from today, still open, followed
  up for today or pinned), replacing the 30 Oct "middle of everything, down to 60%"; Fit zooms
  out no further than 80%.
- **New cards don't shove the rest:** cards nobody moved take their spots in the order they
  first showed, so a new card goes into the next free spot. Newest first moved every loose card
  along one place each time something new came in.

## Asked in chat — 10 Nov 2026 (tabs in notepads, the Organise menu on top)
No mockup needed:
- **Tab indents in notepads** (notepad windows, Notes, MOPs, wiki pages, board notes): Tab puts
  in a tab, or indents every selected line; Shift+Tab takes one off. Escape and then Tab moves
  on to the next control as before. Read and Run show tabbed lines indented the same way (a tab
  or two spaces is one step), instead of flattening them.
- **The Organise menu opens over notepad windows**, the bell and the bottom bar.

## Asked in chat — 6 Nov 2026 (notes, MOPs and wiki audit)
No mockup needed:
- **Notes is a tab** beside the Wiki (Desk, Day, Timesheet, Notes, Wiki), out of the Organise
  menu, which keeps Tickets, Projects, Repeating and Lists. Keys 1 to 5 for the tabs, 6 for the
  menu (one fewer at home).
- **Finding a MOP's ticket again:** the ticket number on a MOP, on a wiki page's On tickets and
  on a MOP in Notes is a link that shows that ticket on the Tickets page. A MOP put on a ticket
  that wasn't on any day yet puts the ticket on today's Tickets tray, so it's on the Desk. Find
  finds MOPs by their ticket number. A ticket on no day, clicked on the Tickets page, opens its
  MOP and offers Add to today.
- **Notes keeps notes:** wiki pages and templates show in Notes only when searching, marked In
  the wiki, and open in the wiki. A MOP in Notes shows its ticket and status and opens with Read,
  Edit and Run; its title can be changed in Edit.
- **Save as template** (promised in round 18) is on MOPs and on wiki pages' ⋯ menu: a copy goes
  to Templates, open to edit; the MOP or page stays as it is.

## Round 18 — 4 Nov 2026 (a wiki, MOPs on tickets, fewer ways round)
Cards in `tools/signoff/rounds/r18.json` (mockups `mocks/r18-*.html`), on the rounds 8 to 14
sheet, which the owner chose to keep using. All approved:
- **The card that popped up by itself** is gone (both causes stay fixed, with a test).
- **Wiki** beside Notes, not instead of them: pages in spaces, pages under pages, `[[` links,
  Linked from, On tickets, Find searches pages first. Earlier versions of each page, and
  pictures when the picture step comes. Export a space as Markdown files (with the usual
  warning). Sharing a space with a team waits for Phase 2. Template blanks become `{{name}}`,
  since `[[` makes a link. Only the Page note kind moves into the wiki.
- **Notes stay** (Daily, Jots, Meetings) and move into the Organise menu. Any note's
  right-click menu gets **Change to ▸ Jot / Daily / Meeting** and **Move to the wiki…**; `[[`
  links work in notes and ticket notepads too.
- **MOPs live on their change ticket**, made from a wiki template (blanks asked once; the
  ticket and title fill themselves). Status Draft, Ready, Running, Done, Backed out. Read, Edit
  and Run; ticks keep their times; Copy run log and Copy as plain text; the change window shows
  in the bell and on the bottom bar. The MOP notebook window retires (Run and line numbers move
  into the MOP tab). Existing templates go to the wiki's Templates space, other MOPs become wiki
  pages in a MOPs space. The owner asked how a long list of templates stays easy to pick from and
  how templates are made: the picker searches and puts recently used and the project's own
  templates first; templates are made with + Template in the Templates space or Save as
  template on any page or MOP.
- **Pulling a template onto a ticket is quicker** (owner ask: "an easier way of pulling a
  template for a ticket"). Every open ticket shows **+ MOP** (Desk cards and an entry's
  slide-out too), the ticket slide-out has a **Use a template** button, and Ctrl+Space finding a
  ticket offers **Use a template on it**. In the picker, the number keys 1-9 pick, Enter in the
  search takes the top match, and a template with nothing left to type (only the ticket and
  title) makes the MOP in one click with no second step.
  MOP templates no longer get a card on the Desk; they live in the wiki's Templates space.
- **Top bar:** four tabs where you work (Desk, Day, Timesheet, Wiki), an **Organise ▾** menu
  with Tickets (was Items), Projects (a new page), Repeating, Lists and Notes, and Settings as a
  gear. Keys 1 to 4 for the tabs, 5 for the menu.
- **One name each:** Tickets tray; Scrap (Jot is only a note kind); Archive and Bring back for
  notes and Desk cards; Clear old cards…; one Follow up section (Tomorrow or Pick a day);
  Notepad; Timesheet; Book a holiday (8 h).
- **Cut:** the Done tickets board (Tickets › Done; the Done today pile stays), meeting notes
  made anywhere but their meeting's board, the second welcome after unlocking (While you were
  away folds into Where was I?), and Follow up tomorrow where a Follow up section has it.

## Asked in chat — 2 Nov 2026 (tickets onto entries, cards keep their spot)
No mockup needed:
- **Add to an entry:** a ticket card on the Desk (from the Tickets tray) has **Add to an entry**
  in its menu; click the entry and the ticket number joins that entry's tickets. The ticket keeps
  its own time in the tray, folds into the entry's tickets strip, and ticking it done ticks it on
  both. Undo takes it off the entry again. The day's Tickets total can't be picked.
- **Same spot after a swap:** a jot logged as an entry, or an Inbox scrap logged from its Desk
  card, becomes an entry card in the same spot (and the same pile) it had. Undo brings the jot
  back to its spot.

## Round 17 — 2 Nov 2026 (try-it checklist)
- **Sign-off sheet:** round 17 is a checklist: one card per new change, then one per part of the
  app. Tick what you've tried, then Approve or Needs changes. Answered rounds move to Archive.
- **Approved and merged:** adding a tray ticket card to an entry (#57), logged jots and scraps
  keeping their Desk spot (#57), and the Tickets panel reloading after ticking an entry's ticket (#45).
- **Idea from the owner, not built yet:** archiving an entry card that holds a ticket asks whether
  the ticket can be closed; if not, the entry is archived and a card for the ticket takes its place
  on the Desk.
- **Piles:** the owner mostly uses drawn boxes rather than piles and hasn't found how piles work
  yet, so piles need a clearer way in (worth a look on a later round).
- **Still open on the sheet:** the routine dependency updates (#49 to #55) and the walk-through
  cards for each part of the app.

## Round 15 — 30 Oct 2026 (the Desk: lines, opening, double-click, finding your way)
Cards `r16-desk-fixes`, `r16-desk-lines` and `r16-desk-ideas` (`tools/signoff/rounds/r16-desk.json`,
mockups `mocks/r16-desk.html`), approved:
- **Opening:** when Shiftbook starts, the Desk opens on the middle of the cards and boxes (zooming
  out no further than 60%), not where it was left. (Changed 10 Nov: 100% on today's cards.)
- **Double-click:** an entry (any day) opens its details; a ticket opens its notepad full screen.
- **Lines:** cards sharing a ticket link one to the next, oldest first; one word link per card
  (word links stay on). Lines run edge to edge at each card's real height and follow drags.
- **Line look (C):** lines are faint until you point at (or tab to) a card or pile; then its own
  lines come up solid and the rest fade back.
- **Go to:** a Go to list in the toolbox glides to a box; Everything fits the whole Desk.
- **Not now:** a little map in the corner, and Show on Desk from Find.

## Round 15 — 27 Oct 2026 (the MOP notebook)
Card `r15-mopbook` (`tools/signoff/rounds/r15-mopbook.json`, mockups `mocks/r16-mopbook.html`),
approved. The owner writes MOPs in Notepad++ and wanted something like it:
- **Shape (A):** a floating window with a tab per MOP, like Notepad++. It rolls up, minimises to
  the bottom bar and fills the screen; where it is and which tabs are open come back next time.
- **Files:** drop files anywhere on Shiftbook (or Add MOP files…) to copy them in. Each becomes
  an encrypted MOP or template, picked per file; the files are never changed. Plain text for
  now; Word files are told to save as plain text first (.docx reading is a later step).
- **Templates:** Use as template keeps `[[blanks]]`; New from this template asks for each blank
  once and fills it in everywhere. Blanks left empty stay highlighted.
- **The owner's note:** "the option to have it be numbered" with character counts and what's
  selected, "other modes like maybe minimal", and "checkbox style that crosses out that section
  under it", "quickly editable via the same window". Built as three modes switched at the top of
  the window, all editable: Numbered (a line number toggle and a status bar with line, column,
  lines, characters and the selection), Minimal (just the text) and Checklist (ticking a heading
  or step crosses out the lines under it, down to the next one at the same level). Ticks are
  stored beside the MOP, not in its text, and Clear ticks starts a fresh run.
- **Save as a text file** writes an unencrypted copy after a warning (rule 10).

## Code review — 27 Oct 2026 (keeping tickets in step)
The owner asked for a step back over the whole app and approved the cleanup plan in chat
("confirmed please continue"), including ts-rs for the UI's types (decision card).
- **Back-dated work doesn't reopen a ticket.** Adding a ticket to a day before its newest day
  (logging forgotten work) takes the ticket as it stands: a done ticket stays done. Work on its
  newest day or later still reopens it, as before (`core::items::back_dated`).
- **Taking a ticket out puts its tick back.** Removing a tray row, an entry's ticket or a whole
  entry (and Undo) sets the ticket's done tick from its newest day still there
  (`core::items::done_from`). A ticket on no day any more leaves the Items view.
- **Mark done on a repeating thing** always makes or ticks its own entry, never the Tickets
  tray's roll-up, which comes and goes with the tray.
- **ts-rs for the UI's types** (decision card, "Yes, add ts-rs"): build-time only, behind a
  `ts` feature. The first check found two real mismatches, both fixed: a minimised window was
  sent as "minimised" where the UI expects "min" (it came back wrong after a restart), and the
  bell's repeating-thing line was sent `next_due` where the UI reads `nextDue` (no due day).
- **One change signal in the UI:** `refresh()` bumps `app.changed`; the Items view, drawers and
  floating windows load again on it. A floating notepad never overwrites text written elsewhere
  since it opened: it offers "Keep mine" or "Show the newer one" (closing keeps both).
- **Sync keeps tickets used on both devices.** Two items for one ticket number become one (the
  notepads merged, none lost) instead of the second being left out with its tray rows and
  entry tickets. After a merge each touched day's Tickets entries are counted again from its
  tray, and every touched ticket's copies are put back in step.
- **Kept on purpose:** the unused `timesheet_weeks` table stays, because dropping it would stop
  older backups and sync files from loading. Items' `kind`/`title` columns stay for the planned
  items work. The dead "unstack a card" command is gone (moving a card already does it).
- **Not split yet:** the biggest files (Canvas.svelte, work.rs, api.rs) wait until the other
  open branches touching them have landed, to avoid merge clashes.

## Round 15 — 27 Oct 2026 (lining cards up)
Card `r15-lineup` (`tools/signoff/rounds/r15-lineup.json`, mockups `mocks/r15-lineup-*.html`),
approved with A and the buttons:
- **Shift + drag a card lines it up** (A). Shift + drag on empty paper still draws a box. The
  owner asked for it to be "dynamic like Lucidchart" and to "consider drawn boxes and lining up
  inside them", so it uses smart guides: other cards' edges, a box's inside edges and middle,
  and even spacing with the row or column, each shown with red guide lines.
- **Line up buttons:** In a row, In a column and Tidy grid on the selection bar, with Undo.

## Round 15 — 27 Oct 2026 (copying responses while Protected)
- **Responses stay one click away:** each response in Settings → Responses gets a Copy button,
  and the Tickets card's copy button gets the word "Responses". Both copy even while copying is
  blocked; Ctrl+C blocking itself is unchanged.

## Round 15 — 26 Oct 2026 (turning protection off)
- **Copy and screenshot protection switches:** Settings → Security gets two switches, "Block
  copying text" and "Hide from screenshots", both on by default. Turning one off asks once with a
  short warning. With one off, the Protected button guards only the other; with both off it
  leaves the top bar. The recovery key's Copy button keeps its 60-second clipboard clear.

## Round 15 — 27 Oct 2026 (putting entries away)
Card `r15-putaway` (`tools/signoff/rounds/r15-putaway.json`, mockups `mocks/r16-putaway.html`),
all approved. The owner suggested a built-in drawer called Archive, which is how it's built:
- **Put away** (entry cards and done tickets, in the card's menu) files the card in the
  **Archive** drawer, always first in the cabinet. An entry card takes its other days of the
  same work with it. Undo is offered; the Archive drawer and the Archive board have Back on the
  Desk. Hours, tickets and notes are never touched.
- **Tidy up…** on the Desk's bottom bar: everything from before today, everything older than
  this week, or the cards picked with Select. Notes, open tickets and pinned cards stay.
- **How long entries stay:** Settings → Look → The Desk, 1, 3, 7 (default) or 14 days.
- **Cards I moved** leave after the same time, unless pinned, counted from the later of their
  own day and the day they were last moved (so a card brought back doesn't vanish at once).
  A switch keeps moved cards until they're put away, as before.

## Round 15 — 26 Oct 2026 (changing an entry's name)
Card `r15-rename` (`tools/signoff/rounds/r15-rename.json`, mockups `mocks/r16-rename.html`),
both parts approved:
- **Rename on the entry:** a ✎ appears when you point at an entry on Day or an entry card on the
  Desk; F2 or **Rename** (first in its right-click menu) does the same. The name becomes a box:
  Enter or clicking away saves, Esc cancels, and a note offers Undo. Where the entry isn't shown
  as a row or card (in a pile), Rename opens its details instead.
- **In the details:** the "What" box is now **Name**, with a ✎, and shows **✓ Saved** for a
  moment after a change. A blank name puts the old one back.

## Round 15 — 26 Oct 2026 (work that keeps coming back)
Card `r15-repeating` (`tools/signoff/rounds/r15-repeating.json`, mockups
`mocks/r16-repeating.html`); the owner asked where certificate renewals belong ("would that be
a project?") and approved all three, with the recommended picks.
- **Repeating things hold work** ("Build it"): a repeating thing is a peer of projects. Entries,
  Log work (`#name`), entry details, the Tickets tray and a ticket's item can count time under
  it; tray tickets roll up per project or repeating thing. Logging work against it doesn't mark
  it done.
- **Codes** ("On the thing and its kind"): a repeating thing can have its own timesheet code,
  and a kind of repeating thing gets a line under Customize → Timesheet → Default codes. Order:
  entry → project or repeating thing → its kind → category → Tickets → Unassigned.
- **Start renewal and past renewals** ("Build it"): Due soon has Start renewal (Log work opens
  filed under the thing) and Renewed…; Renewed… keeps the new expiry date, and the Repeating view
  lists past renewals with their tickets, time and renewed-to date.

## Round 15 — 26 Oct 2026 (one record per ticket, task or chore: the mockups)
Card `r15-things` (`tools/signoff/rounds/r15-items.json`, mockups `mocks/r15-items.html`),
approved.
- **Bell** ("Good"): each item once, with Open, Tomorrow and Done; a ticket shown to follow up
  isn't counted again under still open.
- **Menu** ("Good"): one **Follow up** on every menu, the item slide-out and a pin's chip
  (Later today, next work day, In 3 days, Next week, Pick a day, No follow-up). A pin's chase day
  and "Bring up tomorrow" are the same follow-up day now.
- **Log work** ("Ask me, as shown"): typing the title of earlier work asks once "Add to …?";
  work already logged that day joins without asking. A known ticket shows its time so far,
  project and notepad, in Log work and the tray.
- **Items view** ("Good, add it as a view"): Open / Follow up / Done, by project and kind, with
  find; it takes over the Done tickets board.
- **Desk cards for tasks and chores** ("Good"): needs Tasks (roadmap M4) first; asked in the
  thread whether to build Tasks now or as its own step.

## Round 15 — 26 Oct 2026 (a timesheet code for tickets)
Card `r15-codes` (`tools/signoff/rounds/r15-codes.json`, mockups `mocks/r16-codes.html`); the
owner asked "why can't I have a default code for tickets?" and ticked all three. They asked
that long codes still fit.
- **A code for tickets:** Customize → Timesheet's "Categories → codes" becomes **Default
  codes**, with a **Tickets** line on top. A day's Tickets entry gets it when nothing else
  gives it a code: entry → project → category → **tickets code** → Unassigned. Tickets with a
  project keep the project's code. It applies to past weeks too.
- **A code on each entry:** entry details show a **Timesheet code** picker. Its first choice
  is "Use the usual code (… , from the project / category / your Tickets code)"; picking
  another sets it for that entry only (the Tickets entry too).
- **Pick a code on the Timesheet:** an Unassigned line has **Pick a code**. On a line with a
  Tickets entry, "Use it for tickets from now on" (on by default) sets the tickets code;
  otherwise, or unticked, it sets the code on that line's entries.
- **Long codes:** pickers never grow past their box; a long chosen code is written out in full
  under the picker, and Pick a code's choices wrap inside their buttons.

## Round 15 — 25 Oct 2026 (one item per ticket)
- **One item per ticket, task or chore** (asked in chat: "I like all your recommendations";
  write-up "Tickets, plans and projects: one clearer model"): a new **item** record that
  tray tickets, entry tickets and later tasks and chores point at, with one done tick, one
  notepad and one follow-up date. Projects stay as they are. Built in four steps; anything
  visible waits for its mockup on the sign-off sheet (card `r15-things`), which the owner
  asked for before any UI change.
- **Step 1 (built, nothing visible moves):** one item per ticket number (ignoring case).
  Ticking a ticket done finishes it everywhere it appears; unticking reopens it from that
  day on; its notepad is the same everywhere; pasting it again finds it (open again, with its
  notepad and the project it was last given). Tickets from before items join theirs on
  unlock: the newest row decides done and project, and different notepads are merged under
  "Earlier note" lines so none is lost. A ticket number that comes back later is the same
  ticket, reopened, with its old notes (recommended pick on the card).
## Round 15 — 25 Oct 2026 (home use and repeating things)
- **What's Shiftbook for?** (r15-home): a real goal, not a side mode. First run asks **Work,
  Home or Both** after the recovery key; Settings → Look can change it any time. Home turns the
  hours targets off (0 every day), locks after 60 minutes instead of 15, hides the Timesheet
  (keys become 1 to 6) and the week-pack day options, shows home starter categories (Home,
  Money, Health, Family, Car, Admin, Errands) and repeating kinds (Bills, Home upkeep, Car,
  Health, Documents, Birthdays), and swaps words (Tickets → References, Meetings → Regular
  events, MOP → Step-by-step guide, Log work → "Done something?"). Values the user added are
  never touched. Both keeps the work words and adds the home pieces. Rules: `core::home`.
- **Done without time** (r15-home): in Home and Both, Log work has a **✓ Done** button that saves
  the line with no minutes; such entries show a tick instead of 0h. With no hours target the
  Desk and Day count "things done" instead of the hours ring.
- **Lists** (r15-home, built with Tasks/M4): reusable checklists (shopping, packing, before we go
  away) on their own screen (key 6, or 5 at home). Paste several lines to add them all; **Reset
  for next time** unticks everything and keeps the items. Stored as tasks with `is_list` and their
  checklist items (migration 0016).
- **Repeating things** (r15-recurring): the M3 recurring screen is built now (key 5, or 4 at
  home): things that repeat (pick how often and when it's next due) or expire on a date (with how
  often they renew). **Mark done** adds a no-time Done entry on the day, with Undo; things that
  expire ask for the new expiry date. Overdue and due-soon things show on the Desk (**Due soon**)
  and in the bell with Done. **Yearly** (already a starter frequency) covers birthdays and renewals.
- **While you were away** (r15-recurring): on unlock (and when the day changes) the bell opens on
  what came due, or what you said to chase, since Shiftbook was last open. No new plugin and no
  system notifications. Last-open day is kept in prefs (`app.last_open`).
- **Keys:** 1 Desk, 2 Day, 3 Timesheet, 4 Notes, 5 Repeating, 6 Lists, 7 Settings (at home the
  Timesheet is hidden and the rest move up one).

## Round 15 — Android — 25 Oct 2026
Proposal: [Shiftbook in your pocket](https://claude.ai/artifact/CufAB8vtd1KpGsRzwTH967);
cards `r15-android` and `r15-android-ideas` (`tools/signoff/rounds/r15-android.json`). The
owner approved every recommendation in chat and asked for mockups before any UI is built, so
the screens are on the card and still need sign-off.
- **Scope:** the phone starts as a companion (log work, capture, today, the bell, reading
  notes), not the full Desk canvas. Same Tauri 2 app, core and storage; no separate codebase.
- **Phone and computer data:** an encrypted sync file each side makes and merges, moved by the
  user any way they like. Shiftbook still never goes online. Merges by id and `updated_at`,
  newer edit wins, safety backup first.
- **Fingerprint unlock:** offered, off by default. Built on Android's own BiometricPrompt
  (Android 11 or newer) rather than `tauri-plugin-biometric`, so no new package; see SECURITY.md.
- **Due reminders:** local notifications that count what is due and never show titles. Built
  with a little Kotlin of our own rather than `tauri-plugin-notification`.
- **Install:** a signed APK from GitHub releases; no Play Store or F-Droid for now.
- **First step:** a test build that sets up, locks and unlocks on an Android emulator, to prove
  SQLCipher builds for Android. If it can't, stop and ask (SECURITY.md).
- **Ideas A–H all approved** (sign-off, 25 Oct): "do all these and push it, I'll test it". As
  built: swipe right on an entry for +15 min, left for Timer and Delete (Undo on each);
  hour and recent-project buttons in capture; Share → Shiftbook with a choice of the tray, one
  entry or a scrap; long-press icon shortcuts (Log work, Start the timer, Jot a note); the timer
  asks about time in the background from 5 minutes on (`core::timer::away_question`); a timer
  tile and a quiet "Timer running" notification while Shiftbook is in the background; a
  wrap-up nudge; "Where was I" as on the computer.
- **Phone security defaults:** lock after leaving the app, default 1 minute (straight away, 1,
  5 or 15); screenshots blocked (`FLAG_SECURE`) with the same Protected pill as the computer;
  Android cloud backup and device transfer off; no INTERNET permission in release builds.
  Password hashing on a phone stops at 256 MiB of memory and adds passes instead.
- **Nudges** (due reminder, wrap-up): off by default, work days only, counts and times never
  titles (`core::nudge`). The app plans the next one each time it's opened; Android shows it
  then. Turning one on is when Android asks for permission to notify.
- **Sync file** (Settings → Phone and computer, on both): "Make a sync file" saves a
  `.shiftsync` (the backup format and encryption, everything in it); "Open a sync file" shows
  what it would bring in, then merges after a safety backup. Rows match by id, the newer edit
  wins, deletes travel (and can be brought back), settings stay on each device. Edits made on
  both since the last swap are listed by name. Only copies that started from the same data can
  swap: set the phone up by restoring a computer backup. A file from another key asks for that
  device's password or recovery key, as a backup does. Something that clashes with a different
  record here on a "one per day" rule (both used the same day's Tickets tray) is left out and
  counted.
- **No new packages for the phone so far:** notifications, the tile, shortcuts, sharing and the
  file picker are a little Kotlin of our own (`gen/android/.../PhonePlugin.kt` and friends)
  instead of the notification plugin.

## Round 15, quality of life — 25 Oct 2026
Built as pictured on the `r15-qol-*` mockups; the owner will try them and say which help most.
- **Paste on the Desk:** text that is only ticket numbers goes to the Tickets tray and asks
  "Time on them so far?" where the pointer is; anything else becomes a jot there (Undo).
- **Find does everything; `/` opens it:** commands grouped Go to / Do / Settings (boards by name,
  wrap up the day, back up now, copy for stand-up, fit, tidy, timeline, timer, each Settings
  page), days like "fri", "last friday" or "12 oct", and "help" lists everything.
- **Bring up…** offers a few work days, next week and Pick a day…, not only tomorrow.
- **Copy for stand-up:** your last day with work and what you start with today, as plain lines;
  the two headings are yours to name (Settings → Your day).
- **Ctrl+Z undo with a history:** the last 20 changes with an Undo button; typing "undo" in Find
  lists them, and undoing an older one undoes the ones after it. Redo where the change knows how.
- **Your own time buttons:** up to five, used in Log work, on jots and for tickets.
- **Log a meeting from the bell:** a series says how long it usually lasts and its project; when it
  finishes the bell offers Log / Other time… / Skip, linking the entry to the meeting note.
- **Just today** (bottom bar, key T) fades cards that aren't from today, still open, brought up
  for today or pinned.
- **Timesheet reminder:** from midday on your last work day the bell says the week isn't entered
  yet, until every day is ticked off; "Remind me at…" hides it for two hours.
- **Quick unlock with a PIN:** as written in SECURITY.md. Because the PIN is never stored, after
  the day's first password unlock a small box asks for today's PIN (Skip is fine). The owner was
  asked on a card whether to keep that box or set it only from Settings.
- **The 11 newer ideas** (`r15-qol-new`) wait until the owner has tried these.
- **Drag with the right button too** (card `r15-rightdrag`, approved 26 Oct): Settings → Look →
  Mouse, off by default. When on, a right press that moves drags cards, piles and areas, slides
  the Desk, or moves a window or drawer; one that doesn't move still opens the menu, on every
  system (the menu is held until release where the browser sends it on press). Selecting and
  Box stay on the left button. Pref `ui.right_drag`; menu timing in `web/src/lib/rightDrag.ts`.

## Round 14 — 20 Oct 2026
- **Done tickets** (asked in chat after trying 0.4.0): tickets ticked done today gather in a
  **Done today** pile on the Desk; at the end of the day they leave the Desk. Still-open tickets
  stay loose. Old ones are found on the **Done tickets** board (newest first, with a filter)
  and in **Find**, which now searches tickets by number, notepad and project.
- **Pins** (asked in chat, no mockup needed): Pin to the bottom bar on any entry, ticket or
  note's right-click menu. Chips sit on the bottom bar (12 at most); click one to open it in a
  window, right-click to set a day to chase it (Today, Tomorrow, In 3 days, Next week) or
  unpin. From the chase day the chip turns orange and the bell lists it with Open and
  Tomorrow.
- **Tickets start still open** (round 14): a pasted ticket starts Still open and is ticked
  when done (the round tick stays). Adding tickets asks **"Time on it so far?"** (5m to 2h,
  15m if skipped). The Tickets and Log work boxes stay separate; Log work's example no longer
  looks like a ticket.
- **Same work, one card** (round 14): on the Desk, entries with the same title and project
  (e.g. a copy made by adding time today) show as one card: the newest day's entry, with the
  total time and the days ("4 h · 2 days"). A Tickets-tray ticket with a number the work has
  folds into its tickets strip. In the tickets box each number shows once; ticking it ticks
  it everywhere it appears. Day and the timesheet still keep each day's entry.
  Giving that card a project (menu, slide-out, dragging into a project's area or Give a
  project) or renaming it changes every day's entry in it, so the card never splits in two
  and the older day never looks like a new copy (fix, 3 Nov 2026). The notepad stays per day.
- **Taking a ticket off an entry** (3 Nov 2026): the Desk's tickets box has a ✕ on each
  ticket that takes it off every day's entry on the card (a Tickets-tray ticket folded in
  stays in the tray), with Undo. The slide-out and the details screen show a ✕ next to each
  ticket chip too; right-click → Remove from this entry still works everywhere.
- **Tickets on entries** (round 14): a ticket added to an entry (Log work, Attach) has the
  same round tick (starts still open) and its own notepad as Tickets-tray tickets; its time
  is the entry's. On the Desk they fold into a strip on the entry's card ("3 tickets · 1
  open"); clicking it opens a box over the Desk with the entry and a card per ticket. Open
  ones count in the bell.
- **Jots into entries** (round 14): a jot's menu (Desk card, Day's Notes card, Notes) has
  **Log it as an entry** with 15m to 2h. Its title becomes what was done, the rest the
  entry's notes, ticket numbers its tickets, and it keeps its project; it lands on today (or
  the day open on Day) and the jot moves to the archive. Undo puts both back.
- **Adding time to an older entry** (round 14): +15m/+30m/+1h lands on the day being worked
  (today on the Desk, the open day on Day): on that day's entry with the same title and
  project, or a copy of the entry there. The older day is never changed by it.
- **Scroll wheel:** on the Desk it zooms around the pointer (was Ctrl + scroll; round 4).
  Shift + scroll or dragging empty paper pans. Over a right-click menu, a drawer's list or a
  slide-out, the wheel scrolls that instead.

## Round 13
- **Desk steps 3 and 4** (boxes, the toolbox and folding boxes up; piles, drawers and Tidy
  into stacks): shown as built, with nothing new to decide. Changes asked for after trying
  them are in round 14.

## Round 12 — 19 Oct 2026
- **Click and right-click:** one click on an entry or ticket (Desk card, Day row, tray ticket)
  slides out a panel underneath with the everyday things: notepad, tickets, project, Bring up
  tomorrow, done / still open and more time. Start the timer shows there only when the timer is
  turned on. Right-click (or More) keeps the full menu, Delete included, on Day and the Desk.
- **Tray tickets with a project:** their minutes count under that project (a "Tickets" entry per
  project per day) instead of the day's plain "Tickets" entry.
- **Windows, bottom bar and bell:** as pictured. The bell shows meeting reminders (a day and time
  per meeting series), recurring tasks due, things brought up for today and tickets still open.
  In-app only for now; no Windows notifications.
- **Full screen** for projects, meeting series, Daily notes and any note or entry: Notebook,
  Board (the sub-canvas) and List; notes can hold pictures and **URL links**.
- **Drawing boxes:** Shift + drag on empty paper, then pick a project, make one or keep it a
  plain label. Also asked for: a collapsible **toolbox** (ways to move around, multi-select, a
  Project tool to move, create and edit projects), moving a project's box moves everything in
  it, and a **collapse** button on project boxes that folds the cards into a count whose colour
  shows their state (all done grey, something coming up orange, and so on).
- **Build order:** as proposed (slide-out and round 11 picks; windows, bar and bell; drawing
  boxes; stacks and drawers; boards, full screen and Archive; pictures, then the meeting
  canvas), all worked in one living pull request.

## Rounds 10 and 11 — 19 Oct 2026
- **Desk step 2** (project areas, links, timeline): approved as built; keep going.
- **A notepad under each entry and ticket**, on the Desk cards and on Day, saved as you type.
- **Bring up tomorrow** in every right-click menu; tomorrow "Where was I?" shows it first.
- **Tickets that aren't done:** the tray becomes **Tickets** with a done tick on each. Unticked
  is **Still open**: its time still counts today and it comes back in tomorrow's tray.
- **Asked for more** (pictured in round 12): a click opens a slide-out under the card or row with
  the everyday options and right-click keeps the full menu (archive, delete, …); the notepad pops
  out into a movable window; a thin bottom bar holds minimised windows on the left and a
  notification bell on the right (to-dos, meeting reminders) whose panel slides in from the right;
  tickets can be attached to projects; a project's full screen holds several notes and pictures;
  boxes on the Desk can be drawn.

## Round 9 — 19 Oct 2026
- **Desk notes and ticket notes:** built as shown (Notes card under Done tickets with Jot, Today
  and Meetings; a few words beside each tray ticket).
- **The Canvas becomes Desk:** the owner works there most of the day, so the Canvas is the home
  view and is called Desk. The structured day view is for starting and ending the day and gets
  a new name (asked on r9-full). The Canvas keeps every capability decided so far; the full
  list and build order are in `docs/CANVAS.md`. It shows the same records as the day view; it
  only adds layout.
- **Releases:** the app's version comes from the release tag, and a release builds once.

## Round 8 — 19 Oct 2026
- **Canvas tidying:** stacks (drop a card on a card; click to fan out) and drawers (one per
  project plus the user's own folders), with a **Tidy into stacks** button. Filed things stay in
  Find and still count on the timesheet.
- **Boards:** any card can be a board with its own canvas, tinted in its colour, with
  breadcrumbs. Shiftbook makes Meetings (a board per meeting series), Daily notes and Projects;
  the user makes any others. The List view shows the same tree. An Archive sits at the bottom of
  the tree; daily notes go there by themselves after 2 weeks; archived things stay in Find.
  This replaces two Round 7 Notes choices: boards now organise notes alongside projects and
  tags, and Daily notes auto-archive after 2 weeks (Jot and Meeting keep the 3-month default).
- **Ticket sign-offs:** rules and per-ticket matching were rejected: which tickets need a
  closing message is random, and Shiftbook only knows the ticket number. Built instead: one copy
  button on the Done tickets tray opens a quick menu of saved responses; picking one copies it.
  No gaps, no matching. Responses are written in Settings → Responses (at most 30).
- **Round 6** (prototype v2, timesheet crib sheet, spreadsheet lessons): approved and built in
  the alpha; codes are typed into Shiftbook by the user.

## Round 7, Notes cards — 16 Oct 2026
- **Notes and archive:** kinds Jot, Daily, Meeting, Page and MOP, organised by project and tags
  (no notebooks). Archived notes leave the lists but search still finds them. Auto-archive is a
  setting, with a soft warning on the note before it moves ("moves to the archive in N days",
  with Keep). Notes search extends the Find box (r7-find), not a second search.
- **MOPs:** fixed sections (why, checks, steps with expected results, rollback) and a Run mode
  that saves a run record. Import and export must be easy and cope with varied documents without
  an AI: rule-based import (numbered lines are steps, "Verify"/"Expected" lines attach to the
  step above, headings sort lines into checks and rollback) with a check screen where each line
  shows where it landed and can be moved; fixes are remembered per template. Export to Word,
  PDF, text and a round-trip Shiftbook MOP file. Approved on the r7-import card.
- **OneNote:** both ways (paste a page, then import sections exported as Word files);
  `quick-xml` approved for reading Word files. Import should handle whatever the notebook holds.
- **Meetings (approved on r7-meeting v5):** one big canvas. Each topic is a coloured area on one
  sheet; topic tabs along the top glide the view to their area, and See all pulls back to the
  whole meeting. Click empty paper to write there, drag blocks, a recent-topics strip, right-click
  a line to make a todo, task, decision or question, a count at the top. Kept throughout: `#name`
  to jump to or start a topic, `[]` `!` `?` marks, an optional agenda written beforehand, open
  items carry to the next meeting in a series, one-click time log on wrap up. The canvas must be
  easy to tidy (a Tidy up that lines blocks up, blocks that snap and don't overlap).
  Earlier rejected tries: topic rail plus results panel (v1); running log, outline and topic
  cards (v2); OneNote-style free page, trail, agenda zones and zoom board (v3).
- **Build order (owner approved, 17 Oct):** notes core, then the meeting canvas, then MOPs, then
  imports. Notes core built: a Notes view (key 3; Settings moves to 4), auto-archive after 3
  months by default (Settings → Notes; 1, 2, 3, 6 or 12 months, or off) for Jot, Daily and
  Meeting notes only, warning on the note for the last 7 days; editing or Keep stops it.

## Round 7 — 16 Oct 2026
- **Week start:** a "My week starts on" setting (any day, Monday by default); approved and merged.
- **"Where was I?":** approved. After a lock, a break of 30 minutes or more, or a new day, the Desk
  shows the wrap-up's "next up" list (first item, then a checklist) or else the last task, its
  tickets and its next step, with Carry on / Something else / Later. Built.
- **"Now doing" timer:** approved as an optional feature, off by default (the owner wouldn't use
  it). Rounds to 15 minutes, saves minutes only, suggests leaving out time away from the keyboard.
  Built: Settings → Your day → Timer; ▶ Start on today's entries; quiet stretches of 5 minutes
  or more count as away; locking keeps it as a paused timer (entry and seconds only).
- **Backups:** approved and merged: a daily automatic encrypted backup after unlock (last 14
  kept), Back up now, and Restore with a preview and a safety copy first. **Delete all data keeps
  the backups**; they still need the password or recovery key they were made with.
- **Log work:** Enter logs the line when it has a time in it (`INC0045678 50m`), otherwise moves to the
  time buttons. A "Same as yesterday" row offers yesterday's routine entries as one-click buttons.
- **Capture finds things:** typing searches entries, days and Inbox scraps, and runs commands (Lock,
  Book holiday, go to a view). A line with hours still logs.
- **Views:** Planner and Canvas are hidden until they're built, so 1 to 3 match the tabs. The settings tab
  stays, renamed **Settings** (owner's pick on the "Done: round 7" card).
- **Readability:** a daily target per weekday for the Desk ring, a slightly darker hint grey, Undo that
  stays 10 seconds and waits while the pointer is over it. Text size: asked whether "I don't want a
  constant text size" means a quick Ctrl + / Ctrl − zoom; building that with the setting beside it.
- **Wrap-up and gaps:** an optional end-of-day wrap-up (off by default) that takes a short list of
  next things, shared with the "Where was I?" card; weekdays with nothing logged get a dot on the ribbon.
- **First-run screens:** restyle setup, unlock and the recovery key in the paper look, after the
  sign-up size fix (PR #7) lands.
- **Small fixes:** time buttons on the keyboard-selected entry, a This week button on the Timesheet,
  Tab stays inside capture and the details panel, plainer names. Shortcuts: holding Ctrl shows an
  overlay of every shortcut (not a ? key), with a subtle hint about it inside the app.
- **Round 7 build:** approved on the "Done: round 7" card and merged.

## Round 6 — 15 Oct 2026
- **Timesheet view:** a "what to enter" crib sheet, not a data-entry grid. Logging happens on the
  Desk (paste a ticket, press 15m/30m/1h) or via capture; the Timesheet view lists, per day, the
  code, hours and a ready-made comment with ticket numbers, with tick-offs and a small effort
  summary.
- **Look:** keep pushing: user-editable project colours, right-click menus everywhere (fold-out,
  close on click-away), a slide-out details panel, and more motion including directional view
  transitions; motion setting Still / Calm / Lively.
- **M1 follow-ups:** after a recovery-key unlock, ask for a new password at once; add "Make a new
  recovery key" next milestone; keep the Copy key button with its warning and 60 s clipboard clear.

## Round 5 — 15 Oct 2026
- **Navigation:** a time ribbon across the top (days as bars of coloured hours), the Desk as home,
  and switchable views: Planner (week/month/year, formerly "Zoom"), Canvas and Timesheet.
- **Canvas:** coloured paper; dragging a card into or out of a project area changes its project
  (with Undo); right-click opens a fold-out menu.
- **Protection:** while protected the window is hidden from screenshots and screen shares (text
  included) and copying text out is blocked; the timed allow button lifts both. The timesheet's
  Copy button keeps working.
- **Core rules:** all choices on the rules card approved (a plain number up to 24 is hours, above
  is minutes).

## Round 4 — 15 Oct 2026
- **Layout direction:** keep the free canvas with a timeline mode (switching must not disturb the
  user's own arrangement), a calendar planner (week, month, year) that folds open, and
  daily/jot/meeting notes in an always-available side strip. Main navigation decided in round 5.
- **Look:** coloured paper without clichés (no tape, torn edges or tilted cards), more colour.
- **Picture editor tools:** box, arrow, highlight, hide (flattened, unrecoverable), crop, text
  labels, numbered steps.
- **Capture protection:** on by default, with a timed "allow screenshots" button (default 10 min).
  Uses Tauri's content protection; reliable on Windows, partial on macOS, unavailable on Linux.
- **M1:** approved to start, with sqlx + SQLCipher, argon2, chacha20poly1305, rand, zeroize,
  secrecy, uuid, time and thiserror. Research current security guidance and CVEs first.

## Round 3 — 15 Oct 2026
- **Look:** the technical skins were also rejected; the shared sidebar-plus-list layout is the
  problem. Round 4 compares layouts as unstyled wireframes before any styling.
- **Notes map:** a free canvas the user arranges, with an option to lay it out as a timeline.
- **New features from feedback:** pictures in notes with a small markup editor (box, arrow,
  highlight, hide, crop), and protection against screenshots and screen sharing with a timed allow
  toggle.
- **Sign-off sheet:** notes to Claude accept pictures.

## M0 — 15 Oct 2026
- TypeScript held at 6.0.x because `svelte-check` 4.7 does not support TypeScript 7 yet.
- The desktop capability grants only `allow-app-info` (not even `core:default`); every later
  command or plugin permission is added explicitly.

## Round 2 — 15 Oct 2026
- **Quick capture:** one box for logging, notes and search, with letters-in-order matching and an
  Inbox for scraps. Works from anywhere via `tauri-plugin-global-shortcut` (approved; needs no admin
  rights), default `Ctrl+Shift+Space`, changeable in Settings.
- **Portable:** runs without an installer on all three systems. Data lives in the user profile by
  default; a `portable` file next to the app keeps data beside it. How others get it: later.
- **Node:** confirmed build-only; build output is never committed; releases are built by CI.
- **Roadmap:** quick capture in M2, look and motion M3, notes M6, notes map M7, portable builds in
  hardening (see round 2 card). ROADMAP.md is updated once the look is settled.
- **Notes map:** links are made automatically (shared tickets, projects, words) and can be removed.
  The main pages are the list view; the map has no separate list mode. Map style: round 3.
- **Look:** paper directions rejected; technical directions in round 3. Keep sliding sheets.
- **Docs:** employer-specific content removed (history rewrite pending a permission).

## Round 1 — 15 Oct 2026
- **Name:** Shiftbook everywhere. Backups `.shiftbak`, data file `shiftbook.db`,
  app identifier `io.github.keyxmakerx.shiftbook`.
- **Scope:** a general-purpose personal tool for anyone (designed with ADHD in mind), not a
  company app. The repo never holds any employer's names, codes, data or internal details;
  workplace timesheet codes and category mappings were removed from the spec (users add their own).
- **New goals** (planned in round 2): meeting notes, quick capture that works when you can't
  remember a name, a process-style notes map, a paper-like look with purposeful motion, and running
  without an installer.
- **Starting point:** fresh repo; docs committed as the base; nothing reused from other projects
  except the sign-off sheet idea. Claude leads the build; the owner reviews visually.
- **Node:** build-time only. The shipped app contains no Node runtime (CLAUDE.md rule 11).
- **Theme:** follow the OS, with a manual light/dark switch in Settings.
- **Sign-off sheet:** visuals first; motion only on cards about motion; a summary card at the end
  of each milestone.
