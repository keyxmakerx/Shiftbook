// The single data contract between the UI and the app. Every method maps 1:1 to a Tauri
// command (Phase 1, `TauriApi`) and to a REST endpoint (Phase 2, `HttpApi`).
// Components import `api` from `$lib/api` (this folder's index) and never talk to Tauri directly.
// Shapes mirror the views in apps/desktop/src-tauri/src/api.rs and the serialized core types.

/** Mirrors `AppInfo` in apps/desktop/src-tauri/src/lib.rs. */
export interface AppInfo {
  name: string;
  version: string;
}

/** Mirrors `VaultStatus` in apps/desktop/src-tauri/src/session.rs. */
export type VaultStatus = 'needs_setup' | 'locked' | 'unlocked';

/** Which secret `unlock` is given. */
export type SecretKind = 'password' | 'recovery_key';

/** What `unlock` tells the UI. */
export interface UnlockOutcome {
  /** Unlocked with the recovery key: ask for a new password straight away. */
  mustSetPassword: boolean;
}

/** What a PIN unlock did (Quick unlock, round 15). */
export interface PinOutcome {
  unlocked: boolean;
  /** Wrong PINs left; 0 means only the password or recovery key works now. */
  triesLeft: number;
}

/** ISO local date, `YYYY-MM-DD`. */
export type IsoDate = string;

/** A file in the backups folder: made automatically, or the copy made just before a restore. */
export interface BackupFile {
  name: string;
  kind: 'automatic' | 'before_restore' | 'before_upgrade';
  /** UTC, RFC 3339. */
  createdAt: string;
  bytes: number;
}

/** What a backup holds, shown before restoring it. */
export interface BackupSummary {
  /** UTC, RFC 3339. */
  createdAt: string;
  entries: number;
  tickets: number;
  projects: number;
}

/** Where a backup to check or restore comes from: a name from `listBackups()`, or the picked file. */
export const PICKED_BACKUP = 'picked';

export type Theme = 'system' | 'light' | 'dark';
export type Motion = 'still' | 'calm' | 'lively';
export type GroupBy = 'code' | 'project';
export type WeekStartDay = 'monday' | 'tuesday' | 'wednesday' | 'thursday' | 'friday' | 'saturday' | 'sunday';

export interface CommentFormat {
  includeTickets: boolean;
  separator: string;
}

/** Why the phone opened Shiftbook. Mirrors the desktop crate's `phone::Launch`. */
export interface PhoneLaunch {
  kind: 'share' | 'log' | 'timer' | 'jot' | 'due' | 'wrapup';
  /** The shared text, for `share`. */
  text: string | null;
}

/** What bringing a sync file in does. Mirrors `shiftbook_storage::sync::SyncReport`. */
export interface SyncReport {
  /** When the sync file was made (UTC, RFC 3339). */
  createdAt: string;
  newEntries: number;
  changedEntries: number;
  newNotes: number;
  changedNotes: number;
  newProjects: number;
  changedProjects: number;
  /** Everything else new or changed (tickets, the tray, scraps, codes…). */
  other: number;
  /** Deleted there and still here; they can be brought back. */
  deleted: number;
  /** Edited more recently here, so they stay. */
  keptHere: number;
  /** Clashed with something here and left out. */
  leftOut: number;
  /** Edited on both devices since the last swap (the first few). */
  clashes: { title: string; winner: 'here' | 'there'; at: string }[];
  clashCount: number;
}

/** Mirrors the desktop crate's `phone::FingerprintStatus`. */
export interface FingerprintStatus {
  /** This phone can (Android 11 or newer with a fingerprint set up). */
  available: boolean;
  /** Turned on in Security. */
  on: boolean;
  /** On, and the password was typed since the phone last started. */
  ready: boolean;
}

/** Mirrors `shiftbook_core::prefs::Prefs`. */
export interface Prefs {
  theme: Theme;
  motion: Motion;
  accent: string | null;
  groupBy: GroupBy;
  comment: CommentFormat;
  weekStart: WeekStartDay;
  autoLockMinutes: number;
  /** Phone: minutes away from the app before it locks (0, 1, 5 or 15). */
  leaveLockMinutes: number;
  /** Daily target in minutes, Monday first (seven numbers). */
  dayTargets: number[];
  /** Text size in percent: 90, 100, 115 or 130. */
  textSize: number;
  /** End-of-day wrap-up time `HH:MM`, or null when it's off. */
  wrapupAt: string | null;
  /** The day the wrap-up was last finished or put off. */
  wrapupClosed: IsoDate | null;
  /** The day the wrap-up was last offered on the way out. */
  wrapupOffered: IsoDate | null;
  /** The optional "Now doing" timer is turned on (off by default). */
  timer: boolean;
  /** "I fill in a timesheet" (on by default): off hides the Timesheet and its reminders. */
  useTimesheet: boolean;
  /** Days a ticket can be still open before its age shows in amber (3 by default). */
  ticketStaleDays: number;
  /** Phone: the due reminder's time `HH:MM` on work days, or null when it's off. */
  remindAt: string | null;
  /** Phone: a wrap-up nudge at the wrap-up time (off by default). */
  wrapupNudge: boolean;
  /** A timer paused by locking, to pick up after unlock. */
  pausedTimer: PausedTimer | null;
  /** Days without a change before a Jot, Daily or Meeting note moves to the archive (0 = off). */
  notesAutoArchiveDays: number;
  /** Today's note starts with the day's meetings. */
  dailyMeetings: boolean;
  /** Today's note starts with what was brought up for the day. */
  dailyBrought: boolean;
  /** Open windows and where they are. */
  windows: WindowSpot[];
  /** The MOP notebook window. */
  mopbook: MopBook;
  /** Where the Desk's "Done today" pile sits; null places it automatically. */
  donePile: [number, number] | null;
  /** The headings of "Copy for stand-up": what was done, what's next. */
  standupWords: [string, string];
  /** Your own time buttons (round 15), shortest first. */
  timeButtons: number[];
  /** The timesheet code for each day's "Tickets" entry, or null (Customize → Timesheet). */
  ticketsCode: string | null;
  /** The timesheet code days off are booked on. */
  timeOffCode: string | null;
  /** Quick unlock with a PIN is on (Settings → Security). */
  quickUnlock: boolean;
  /** Copying text out is blocked until allowed for 10 minutes (on by default). */
  blockCopy: boolean;
  /** The window is hidden from screenshots until allowed for 10 minutes (on by default). */
  hideScreenshots: boolean;
  /** The right mouse button drags on the Desk too (off by default, round 15). */
  rightDrag: boolean;
  /** Days an entry card stays on the Desk by itself: 1, 3, 7 or 14 (`desk.entry_days`). */
  deskDays: number;
  /** Cards you moved stay until put away (`desk.moved_stay`); otherwise they leave after
   *  `deskDays` too, unless pinned. */
  movedStay: boolean;
  /** What Shiftbook is for (round 15). Change it with `setUseMode`, not `savePref`. */
  useMode: UseMode;
}

/** What Shiftbook is for. Mirrors `shiftbook_core::home::UseMode`. */
export type UseMode = 'work' | 'home' | 'both';

/** A repeating thing's state. Mirrors `shiftbook_core::recurring::RecurringState`. */
export type RecurringState = 'inactive' | 'ongoing' | 'needs_date' | 'overdue' | 'due_soon' | 'renewed' | 'ok';

/** A repeating thing with everything worked out (round 15). */
export interface Recurring {
  id: string;
  name: string;
  kind: string | null;
  frequencyId: string | null;
  /** "Every 6 months", or null. */
  every: string | null;
  /** True for things that expire on a date; false for things that come round again. */
  expires: boolean;
  expirationDate: IsoDate | null;
  nextDue: IsoDate | null;
  daysLeft: number | null;
  /** "tomorrow", "3 days late", … */
  dueWords: string | null;
  state: RecurringState;
  /** It belongs in the Desk's panel today: late, due today, or an expiry within a week. */
  onDesk: boolean;
  lastDone: IsoDate | null;
  warnDays: number;
  /** False for routine things that only collect time. */
  alerts: boolean;
  notes: string;
  totalMinutes: number;
  /** Its own timesheet code; null = its kind's code, then the usual rules. */
  codeId: string | null;
}

/** What the Repeating view sends to save one. */
export interface RecurringInput {
  name: string;
  kind: string | null;
  frequencyId: string | null;
  /** True: `date` is the expiry date. False: `date` is when it next comes round. */
  expires: boolean;
  date: IsoDate | null;
  /** Days ahead to warn; null means 30. */
  warnDays: number | null;
  alerts: boolean;
  notes: string;
  /** Its own timesheet code; null = its kind's code, then the usual rules. */
  codeId: string | null;
}

/** One past round of a repeating thing: a renewal, or the work in progress. */
export interface PastTime {
  /** When it was done, or for the round in progress, the last day worked on it. */
  date: IsoDate;
  /** False for the round still in progress. */
  done: boolean;
  minutes: number;
  tickets: string[];
  /** The new expiry date, when the round ended with Renewed…. */
  renewedTo: IsoDate | null;
}

/** What Mark done did, for Undo. */
export interface MarkedDone {
  entryId: string;
  created: boolean;
}

export interface Frequency {
  id: string;
  label: string;
}

/** A reusable list (round 15). */
export interface ShopList {
  id: string;
  title: string;
  items: { id: string; text: string; done: boolean }[];
  done: number;
  total: number;
}

/** What came due while Shiftbook was closed (round 15). */
export interface AwayList {
  /** The last day it was open. */
  since: IsoDate | null;
  items: BellItem[];
}

/** How a window shows. Mirrors `shiftbook_core::windows::WindowMode`. */
export type WindowMode = 'open' | 'rolled' | 'min' | 'full';

/** A notepad or note popped out into a window (round 12). */
export interface WindowSpot {
  kind: CardKind;
  id: string;
  mode: WindowMode;
  x: number;
  y: number;
  w: number;
  h: number;
}

/** A meeting that repeats on set weekdays at a set time; the bell reminds about it. */
export interface MeetingSeries {
  id: string;
  name: string;
  /** Weekdays it meets, Monday first. */
  days: boolean[];
  /** Start, minutes after local midnight. */
  at: number;
  /** Minutes ahead the bell starts reminding. */
  remindMinutes: number;
  /** How long it usually lasts, in minutes (5 to 480); "Log 30m" offers this. */
  lengthMinutes: number;
  /** The project its time is logged to. */
  projectId: string | null;
}

export type SeriesInput = Omit<MeetingSeries, 'id'>;

/** Where today's meeting stands. Mirrors `shiftbook_core::meetings::MeetingToday`. */
export type MeetingToday = { state: 'later' } | { state: 'soon'; minutes: number } | { state: 'started'; minutes: number };

/** What Log work did. */
export interface Logged {
  /** The entry made or added to; when the time went on ticket lines, the one that counts them. */
  entry: Entry;
  /** True when the entry was made by this; false when the time was added to it. */
  made: boolean;
  /** The ticket lines the time went on (a line of tickets with no words). */
  lines: LoggedLine[];
}

/** A ticket line that got time. */
export interface LoggedLine {
  id: string;
  ticket: string;
  /** Minutes before; null when the line is new. */
  before: number | null;
  minutes: number;
}

/** Earlier work with the same title, for Log work's "Add to …?". */
export interface SameWork {
  title: string;
  projectId: string | null;
  recurringId: string | null;
  minutes: number;
  days: number;
  openTickets: string[];
}

/** A ticket item with its time so far (round 15). */
export interface ItemSummary {
  id: string;
  number: string;
  /** The latest title of work it was on ("" when only in the tray). */
  title: string;
  done: boolean;
  note: string | null;
  projectId: string | null;
  recurringId: string | null;
  /** The first and last days it was worked (null when on nothing). */
  first: IsoDate | null;
  last: IsoDate | null;
  minutes: number;
  /** The cards it's on, latest first: `tray:id` or `entry:id`. */
  cards: string[];
}

/** A card's follow-up day: brought up for that day, or a pin's chase day. */
export interface FollowUp {
  kind: CardKind;
  id: string;
  on: IsoDate;
}

/** How long a still-open ticket has been open. Mirrors `shiftbook_core::tray::OpenAge`. */
export interface OpenAge {
  ticket: string;
  /** The day it has been open since. */
  since: IsoDate;
  /** Whole days since then; 0 for a ticket opened today. */
  days: number;
  /** Open long enough to stand out (Settings → Your day sets the number). */
  stale: boolean;
}

/** One thing in the bell's panel. Mirrors `shiftbook_core::bell::BellItem`. */
export interface BellItem {
  when: 'now' | 'today';
  title: string;
  about:
    | { kind: 'meeting'; series: string; at: number; state: MeetingToday }
    | { kind: 'meeting_done'; series: string; name: string; minutes: number; project: string | null; just: boolean }
    | { kind: 'timesheet'; weekStart: IsoDate; hours: string; uncoded: number }
    | { kind: 'follow_up'; card: string | null; nextUp: string | null; on: IsoDate }
    | { kind: 'due'; id: string; state: RecurringState; nextDue: IsoDate; warn: number }
    | { kind: 'change_window'; mop: string; ticket: string; on: IsoDate; at: number; status: MopStatus }
    | { kind: 'todos'; card: string; count: number; words: string }
    | { kind: 'backup_failed'; damaged: boolean }
    | { kind: 'still_open'; tickets: string[] };
}

/** A chip on the bottom bar: an entry, a ticket or a note kept in view (round 14). */
export interface PinItem {
  kind: CardKind;
  id: string;
  title: string;
  /** The day to chase it, if any. */
  chaseOn: IsoDate | null;
  /** Its chase date has come: the chip is orange and the bell lists it. */
  due: boolean;
}

/** A page in the wiki's side list (round 18). */
export interface WikiRow {
  id: string;
  title: string;
  /** 0 for a page at the top of its space. */
  depth: number;
  /** A MOP template. */
  template: boolean;
}

/** A wiki space and its pages, as a tree. */
export interface WikiSpace {
  id: string;
  name: string;
  color: string | null;
  pages: WikiRow[];
}

/** The wiki's side list. */
export interface WikiList {
  spaces: WikiSpace[];
  /** Pages in no space. */
  loose: WikiRow[];
  /** MOP templates, by title. */
  templates: WikiRow[];
}

/** One wiki page, full. */
export interface WikiPage {
  note: Note;
  spaceId: string | null;
  spaceName: string | null;
  /** The pages above it, the top one first. */
  trail: { id: string; title: string }[];
  /** The pages right under it. */
  children: { id: string; title: string }[];
  /** Notes that link to it with [[its title]]. */
  linkedFrom: { id: string; title: string; kind: NoteKind }[];
  /** Tickets whose notepad links to it. */
  onTickets: { number: string; done: boolean }[];
  /** How many earlier versions are kept. */
  versions: number;
}

/** An earlier version of a wiki page. */
export interface NoteVersion {
  id: string;
  title: string;
  body: string;
  /** When it was kept (UTC). */
  at: string;
}

/** Where a MOP on a ticket stands (round 18). */
export type MopStatus = 'draft' | 'ready' | 'running' | 'done' | 'backed_out';

/** A ticket that had other numbers before (round 22): the change was cancelled and raised
 *  again, and its notepad and MOP went with it. */
export interface OldNumbers {
  /** Its number now. */
  number: string;
  /** The numbers it had before, oldest first. */
  was: string[];
}

/** A MOP on its change ticket (round 18). */
export interface MopRun {
  mopId: string;
  title: string;
  ticket: string;
  templateId: string | null;
  status: MopStatus;
  /** The change window's day. */
  windowOn: IsoDate | null;
  /** Its start, minutes after local midnight. */
  windowAt: number | null;
  /** When each ticked line was ticked (UTC). */
  tickTimes: { key: string; at: string }[];
  /** When this run went Running (UTC); cleared when it goes back to Draft or Ready. */
  startedAt: string | null;
  /** When it went Done or Backed out (UTC). */
  finishedAt: string | null;
  /** How long the finished run took, rounded to a quarter hour, to offer as time to log. */
  ranMinutes: number | null;
  /** What was seen at each step that has something written. */
  seen: { key: string; text: string }[];
}

/** A MOP template offered for a ticket. */
export interface MopTemplate {
  id: string;
  title: string;
  /** Its first line, to tell templates apart. */
  hint: string;
}

/** One project on the Projects page (round 18). */
export interface ProjectGlance {
  projectId: string;
  name: string;
  color: string | null;
  archived: boolean;
  /** Minutes this week. */
  minutesWeek: number;
  /** Every minute logged against it. */
  minutesAll: number;
  /** The last day it was worked on. */
  lastWorked: IsoDate | null;
  /** Its tickets still open. */
  openTickets: number;
}

/** A timer paused by locking: the entry and what it had counted (never a start or end time). */
export interface PausedTimer {
  entryId: string;
  seconds: number;
  /** Quiet stretches noticed while it ran, in seconds. */
  quiet: number[];
}

/** What Stop offers to add, rounded to 15 minutes. */
export interface TimerOffer {
  minutes: number;
  /** Without the time away; only when that makes a difference. */
  withoutAway: number | null;
  awayMinutes: number;
}

/** Setting keys `savePref` accepts (see `shiftbook_core::prefs`). */
export type PrefKey =
  | 'ui.theme'
  | 'ui.motion'
  | 'ui.accent'
  | 'timesheet.group_by'
  | 'timesheet.comment_tickets'
  | 'timesheet.comment_separator'
  | 'calendar.week_start'
  | 'security.auto_lock_minutes'
  | 'security.leave_lock_minutes'
  | 'day.targets'
  | 'ui.text_size'
  | 'day.wrapup_at'
  | 'day.wrapup_closed'
  | 'day.wrapup_offered'
  | 'day.timer'
  | 'timesheet.use'
  | 'tickets.stale_days'
  | 'phone.remind_at'
  | 'phone.wrapup_nudge'
  | 'timer.paused'
  | 'notes.auto_archive_days'
  | 'notes.daily_meetings'
  | 'notes.daily_brought'
  | 'ui.windows'
  | 'ui.mopbook'
  | 'desk.done_pile'
  | 'day.standup_words'
  | 'day.time_buttons'
  | 'timesheet.tickets_code'
  | 'timesheet.time_off_code'
  | 'security.quick_unlock'
  | 'security.block_copy'
  | 'security.hide_screenshots'
  | 'ui.right_drag'
  | 'desk.entry_days'
  | 'desk.moved_stay';

export interface Project {
  id: string;
  name: string;
  color: string | null;
  defaultTimesheetCodeId: string | null;
  archived: boolean;
}

export interface ProjectInput {
  name: string;
  color: string | null;
  defaultTimesheetCodeId: string | null;
  archived: boolean;
}

export interface TicketLink {
  fieldName: string;
  url: string;
}

export interface Ticket {
  id: string;
  number: string;
  links: TicketLink[];
  /** Ticked done; false while still open (round 14). */
  done: boolean;
  /** Its notepad. */
  note: string | null;
}

export interface Entry {
  id: string;
  date: IsoDate;
  minutes: number;
  hours: string;
  description: string;
  projectId: string | null;
  /** The repeating thing it belongs to, when it has no project. */
  recurringId: string | null;
  category: string | null;
  notes: string | null;
  timesheetCodeId: string | null;
  tickets: Ticket[];
  /** A roll-up of the Tickets tray (the day's plain one, or a project's). */
  isTray: boolean;
  /** To-dos in its notepad and its tickets' notepads that aren't ticked (round 21). */
  todos: number;
}

/** How to split an entry in two (round 21). */
export interface SplitInput {
  firstMinutes: number;
  firstDescription: string;
  secondDescription: string;
  /** True keeps the first part's project (or repeating thing); false uses `secondProject`. */
  sameHome: boolean;
  secondProject: string | null;
}

/** A split's two entries. */
export interface SplitResult {
  first: Entry;
  second: Entry;
}

/** A merge that was made, with what Undo needs. */
export interface MergeResult {
  entry: Entry;
  /** The tickets that moved over from the other entry. */
  moved: string[];
  minutesBefore: number;
  notesBefore: string | null;
}

export interface EntryInput {
  date: IsoDate;
  minutes: number;
  description: string;
  projectId: string | null;
  /** The repeating thing it belongs to (used when there is no project). */
  recurringId: string | null;
  category: string | null;
  notes: string | null;
  timesheetCodeId: string | null;
}

export interface TrayItem {
  id: string;
  /** The day it was worked on. */
  date: IsoDate;
  ticket: string;
  minutes: number;
  /** The ticket's notepad, if anything is written in it. */
  note: string | null;
  /** False while it is still open: worked on, not finished. */
  done: boolean;
  /** The project its minutes count under; null = the day's "Tickets" entry. */
  projectId: string | null;
  /** The repeating thing its minutes count under, when it has no project. */
  recurringId: string | null;
  links: TicketLink[];
  /** To-dos in its notepad that aren't ticked (round 21). */
  todos: number;
}

/**
 * A still-open ticket from an earlier day: a tray ticket, or a ticket on one of the user's
 * entries (then `id` is the entry ticket's id and `minutes` is 0: its time is the entry's).
 */
export interface CarriedItem extends TrayItem {
  /** The entry it is on, when it isn't a tray ticket. */
  entryId: string | null;
  /** That entry's title. */
  entryTitle: string | null;
  /** The day it comes back, while it is snoozed on the tray's day (round 21). */
  snoozedUntil: IsoDate | null;
}

export interface TrayDay {
  date: IsoDate;
  items: TrayItem[];
  /** Still-open tickets from earlier days (tray and entry tickets), back until they are ticked. */
  carried: CarriedItem[];
  /** The plain "Tickets" roll-up entry (tickets without a project), if any. */
  entryId: string | null;
  minutes: number;
  hours: string;
}

/** One of several lines pasted into Log work. */
export interface CaptureLine {
  /** The line to log: its words without the list marker or the time. */
  text: string;
  /** What it means; `minutes` is set when the line had a time in it. */
  capture: Capture;
}

/** Several lines pasted into Log work, one entry each (round 21). */
export interface CaptureLines {
  lines: CaptureLine[];
  /** Lines past the most taken at once. */
  leftOut: number;
}

/** Mirrors `shiftbook_core::capture::Capture`. */
export interface Capture {
  minutes: number | null;
  hoursText: string | null;
  tickets: string[];
  projectId: string | null;
  /** The repeating thing a #name matched. */
  recurringId: string | null;
  projectQuery: string | null;
  date: IsoDate;
  dayWord: string | null;
  description: string;
}

export interface DayPart {
  projectId: string | null;
  minutes: number;
}

export interface RibbonDay {
  date: IsoDate;
  minutes: number;
  hours: string;
  parts: DayPart[];
  future: boolean;
  /** Nothing logged on a day that has a target. */
  gap: boolean;
  /** Booked as a day off. */
  off: boolean;
}

/** The wrap-up offer on the way out: today's hours against the day's target. */
export interface LeaveOffer {
  logged: number;
  target: number;
}

/** One day of a time-off range: booked with `minutes`, or skipped (`free`: no target that
 * weekday; `logged`: something is on it already). */
export interface OffDay {
  date: IsoDate;
  minutes: number;
  skip: 'free' | 'logged' | null;
}

/** What booking a range off does. */
export interface TimeOffPlan {
  days: OffDay[];
  /** How many days get booked. */
  booked: number;
  minutes: number;
  hours: string;
}

/** Time off that was booked: the new entries (for Undo) and their hours together. */
export interface TimeOffBooked {
  entries: string[];
  hours: string;
}

export interface RibbonWeek {
  weekStart: IsoDate;
  minutes: number;
  hours: string;
  days: RibbonDay[];
}

export interface SheetItem {
  title: string;
  tickets: string[];
  entryIds: string[];
  minutes: number;
}

export interface SheetLine {
  key: string;
  area: string;
  label: string;
  minutes: number;
  hours: string;
  comment: string;
  items: SheetItem[];
  unassigned: boolean;
  projectId: string | null;
  /** Its entries that are a day's "Tickets" entry (from the Tickets tray). */
  rollupIds: string[];
}

/**
 * Where an entry's timesheet code comes from: chosen on the entry, its project (or
 * repeating thing), its category, the tickets code, or nowhere yet.
 */
export type CodeSource = 'entry' | 'target' | 'kind' | 'category' | 'tickets' | 'unassigned';

/** An entry's code and where it came from. */
export interface ResolvedCode {
  code: string | null;
  source: CodeSource;
}

export interface SheetDay {
  date: IsoDate;
  minutes: number;
  hours: string;
  lines: SheetLine[];
}

export interface ProjectEffort {
  projectId: string | null;
  name: string;
  minutes: number;
  hours: string;
}

export type SheetWarning =
  | { kind: 'unassigned'; minutes: number; hours: string }
  | { kind: 'nothing_logged'; date: IsoDate }
  | { kind: 'long_day'; date: IsoDate; hours: string };

/** Mirrors `shiftbook_core::sheet::WeekSheet`. */
export interface WeekSheet {
  weekStart: IsoDate;
  groupBy: GroupBy;
  days: SheetDay[];
  effort: ProjectEffort[];
  minutes: number;
  hours: string;
  ticketCount: number;
  entryCount: number;
  warnings: SheetWarning[];
  tsv: string;
}

export interface Tick {
  day: IsoDate;
  lineKey: string;
  done: boolean;
}

export interface TimesheetCode {
  id: string;
  area: string;
  phaseLabel: string;
  code: string;
  sortOrder: number;
  hidden: boolean;
}

export interface CodeInput {
  area: string;
  phaseLabel: string;
  code: string;
  sortOrder: number;
  hidden: boolean;
}

export interface CategoryCode {
  category: string;
  codeId: string | null;
}

/** A kind of repeating thing ("Certificates") and its timesheet code. */
export interface KindCode {
  kind: string;
  codeId: string | null;
}

export type FieldKind = 'text' | 'number' | 'choice' | 'link';
export type AppliesTo = 'entry' | 'ticket' | 'project';

export interface CustomField {
  id: string;
  appliesTo: AppliesTo;
  name: string;
  kind: FieldKind;
  options: string[];
  linkTemplate: string | null;
  ticketPrefix: string | null;
  hidden: boolean;
}

export interface FieldInput {
  appliesTo: AppliesTo;
  name: string;
  kind: FieldKind;
  /** Choices, one per line. */
  options: string;
  linkTemplate: string;
  ticketPrefix: string;
  hidden: boolean;
}

export interface CustomValue {
  fieldId: string;
  value: string;
  /** For link fields: the value turned into a link (shown and copied). */
  link: string | null;
}

export interface InboxItem {
  id: string;
  text: string;
  createdAt: string;
}

/** One thing on the "next up" list (written at the wrap-up, shown by "Where was I?"). */
export interface NextUpItem {
  id: string;
  text: string;
  done: boolean;
  /** For a thing brought up from a card: the day it comes up. */
  from: IsoDate | null;
}

/** A saved response: a message kept for pasting into tickets, copied from the tray. */
export interface SavedResponse {
  id: string;
  /** Name shown in the menu. */
  name: string;
  /** The message that gets copied. */
  text: string;
}

/** A saved response ready to copy, its blanks filled in (round 21). */
export interface FilledResponse {
  id: string;
  name: string;
  /** The message with {ticket}, {date} and (once a name is given) {name} filled in. */
  text: string;
  /** It has a {name} blank and no name was given: ask for one, then ask again with it. */
  asksName: boolean;
}

/** A saved response as typed in Settings (a blank name uses the message's first line). */
export interface ResponseInput {
  name: string;
  text: string;
}

/** What a card on the Desk (the Canvas) shows. Mirrors `CardKind` in crates/core/src/canvas.rs. */
export type CardKind = 'entry' | 'tray' | 'note' | 'inbox';

/** One card on the Desk: where it sits and the record it shows (exactly one is set). */
export interface CanvasCard {
  kind: CardKind;
  id: string;
  x: number;
  y: number;
  z: number;
  /** The owner moved it; false means it was placed automatically this time. */
  placed: boolean;
  /** Its spot when the Desk is laid out as a timeline. */
  timelineX: number;
  timelineY: number;
  /** The box it sits in ("project:<id>" or "label:<id>"), if any. */
  inBox: string | null;
  /** The pile it's in, if any (it shows at the pile's spot). */
  stack: string | null;
  entry: Entry | null;
  tray: { item: TrayItem; date: IsoDate } | null;
  note: Note | null;
  inbox: InboxItem | null;
  /** For an entry: the same work on other days, folded into this card, newest first. */
  work: Entry[];
  /** The minutes across this card and `work` (only when there is other work). */
  workMinutes: number | null;
  /** Tickets-tray tickets with a number this work has, folded into this card. */
  folded: { item: TrayItem; date: IsoDate }[];
  /** Stays bright under "Just today": from today, still open, brought up for today or pinned. */
  justToday: boolean;
}

/** A project's area on the Desk: cards dropped inside get its project. */
export interface CanvasArea {
  projectId: string;
  x: number;
  y: number;
  w: number;
  h: number;
  /** Folded up to its name and a count. */
  collapsed: boolean;
  /** Cards inside it. */
  count: number;
  status: BoxStatus;
}

/** How a box's cards stand. Mirrors `shiftbook_core::canvas::BoxStatus`. */
export type BoxStatus = 'quiet' | 'today' | 'waiting';

/** A pile of cards on the Desk. */
export interface CanvasStack {
  id: string;
  /** Its name; null shows the count. */
  name: string | null;
  x: number;
  y: number;
  count: number;
  /**
   * The "Done today" pile Shiftbook keeps (id `done`): tickets ticked done today. It can be
   * moved (saved as the `desk.done_pile` preference) and fanned out, not renamed or filed.
   */
  done: boolean;
}

/** A drawer in the cabinet: the Archive (key `archive`, always first), a project's
 *  (`project:<id>`) or a folder (`folder:<id>`). */
export interface CanvasDrawer {
  key: string;
  name: string;
  color: string | null;
  /** Cards filed in it. */
  count: number;
}

/** What Tidy into stacks did, for Undo. */
export interface TidyResult {
  stacks: string[];
  before: { kind: CardKind; id: string; x: number; y: number }[];
}

/** A plain labelled box on the Desk: it only groups cards. */
export interface CanvasLabel {
  id: string;
  label: string;
  x: number;
  y: number;
  w: number;
  h: number;
  collapsed: boolean;
  count: number;
  status: BoxStatus;
}

/** One card, by what it shows and the record's id. */
export interface CardRef {
  kind: CardKind;
  id: string;
}

/** A line between two cards: automatic (with why) or drawn by hand. */
export interface CanvasLink {
  a: CardRef;
  b: CardRef;
  reason: { kind: 'ticket'; text: string } | { kind: 'word'; text: string } | null;
  drawn: boolean;
}

/** Everything on the Desk. */
export interface DeskData {
  /** Bottom first. */
  cards: CanvasCard[];
  areas: CanvasArea[];
  labels: CanvasLabel[];
  stacks: CanvasStack[];
  drawers: CanvasDrawer[];
  links: CanvasLink[];
  /** The timeline's days, oldest first, with where each column starts. */
  axis: { date: IsoDate; x: number }[];
}

/**
 * A board you can step into (see crates/core/src/boards.rs): `desk`, `projects`,
 * `project:<id>`, `meetings`, `series:<id>`, `daily`, `folder:<id>` or `archive`.
 */
export interface BoardChild {
  key: string;
  title: string;
  /** A project's colour. */
  color: string | null;
  /** Cards on it (for Projects and Meetings: the boards inside). */
  count: number;
  /** The boards inside it (only filled in the tree). */
  children: BoardChild[];
}

/** A board's full screen. */
export interface BoardData {
  key: string;
  title: string;
  /** A project's colour, for the tint. */
  color: string | null;
  /** From the Desk down to this board. */
  trail: { key: string; title: string }[];
  /** It has a canvas of its own (Projects, Meetings, Archive and the Desk's list don't). */
  hasCanvas: boolean;
  children: BoardChild[];
  /** Newest first, each with its spot on this board. */
  cards: CanvasCard[];
  /** For a project: every minute logged against it. */
  minutes: number | null;
  /** For a project: its tickets still open. */
  openTickets: number;
  /** An archived project. */
  archived: boolean;
  /** Every board from the Desk down, for the tree beside it. */
  tree: BoardChild[];
}

/** What brought the user back to Shiftbook. */
export type ResumeTrigger = 'unlocked' | 'break' | 'new_day';

/** The "Where was I?" card: the open wrap-up list (first item first), or else the last entry. */
export interface ResumeCard {
  trigger: ResumeTrigger;
  list: NextUpItem[];
  entry: Entry | null;
  /** When that entry last changed (UTC, RFC 3339). */
  changedAt: string | null;
}

/** Kinds of note. Mirrors `NoteKind` in crates/core/src/notes.rs. */
export type NoteKind = 'jot' | 'daily' | 'meeting' | 'page' | 'mop';

export interface Note {
  id: string;
  kind: NoteKind;
  title: string;
  body: string;
  projectId: string | null;
  tags: string[];
  /** Kept out of auto-archive. */
  keep: boolean;
  /** A MOP template: offers "New MOP from this template" (round 16). */
  template: boolean;
  /** What is ticked off in Checklist mode (line keys; see `mopChecklist`). */
  ticks: string[];
  archived: boolean;
  /** Days until auto-archive moves it, when the warning should show; otherwise null. */
  archiveInDays: number | null;
  createdAt: string;
  updatedAt: string;
  /** Web addresses written in it, in order. */
  links: string[];
  /** To-dos in it that aren't ticked (round 21). */
  todos: number;
}

export interface NoteInput {
  kind: NoteKind;
  /** Blank uses the first line of the body. */
  title: string;
  body: string;
  projectId: string | null;
  /** Tags as typed, comma-separated. */
  tags: string;
  /** Write it as a MOP template (only when creating). */
  template?: boolean;
}

/** One line of a MOP in Checklist mode. Mirrors `shiftbook_core::mop::CheckLine`. */
export interface CheckLine {
  /** What its tick is stored by; empty for a blank line. */
  key: string;
  ticked: boolean;
  /** Ticked, or under a ticked heading or step. */
  crossed: boolean;
}

/** A file dropped or picked to bring in as a MOP, read as text. */
export interface MopFile {
  name: string;
  text: string;
  /** Bring it in as a template. */
  template: boolean;
}

/** What bringing MOP files in did. */
export interface MopImport {
  made: Note[];
  /** Files left out and why (a Word file, not text…). */
  skipped: { name: string; why: string }[];
}

/** How the MOP notebook shows a MOP. Mirrors `shiftbook_core::mop::MopView`. */
export type MopView = 'numbered' | 'minimal' | 'checklist';

/** The MOP notebook window (round 16). Mirrors `shiftbook_core::mop::MopBook`. */
export interface MopBook {
  shown: boolean;
  mode: WindowMode;
  x: number;
  y: number;
  w: number;
  h: number;
  view: MopView;
  /** Line numbers showing. */
  numbers: boolean;
  /** MOPs open as tabs, in order. */
  tabs: string[];
  active: string | null;
}

export interface NoteList {
  /** Best match first when searching, else most recently changed first. */
  notes: Note[];
  /** Archived notes that match but were left out because Include archived is off. */
  hiddenArchived: number;
}

/** What Find turned up, best first. */
export interface SearchResult {
  entries: Entry[];
  inbox: InboxItem[];
  /** Notes, archived ones included. */
  notes: Note[];
  /** Tickets from the Tickets tray, done ones included. */
  tickets: TrayItem[];
  /** Indexes into the command names passed to `search`. */
  commands: number[];
}

/** Mirrors `CommandError` in apps/desktop/src-tauri/src/session.rs, plus `unknown`. */
export type ApiErrorCode =
  | 'unlock_failed'
  | 'weak_password'
  | 'busy'
  | 'already_set_up'
  | 'not_set_up'
  | 'locked'
  | 'storage_error'
  | 'invalid_input'
  | 'not_found'
  | 'duplicate'
  | 'tray_managed'
  | 'not_allowed'
  | 'backup_invalid'
  | 'backup_needs_secret'
  | 'backup_too_new'
  | 'fingerprint_failed'
  | 'sync_not_paired'
  | 'data_damaged'
  | 'data_missing'
  | 'data_too_new'
  | 'upgrade_not_safe'
  | 'unknown';

const KNOWN_CODES: readonly ApiErrorCode[] = [
  'unlock_failed',
  'weak_password',
  'busy',
  'already_set_up',
  'not_set_up',
  'locked',
  'storage_error',
  'invalid_input',
  'not_found',
  'duplicate',
  'tray_managed',
  'not_allowed',
  'backup_invalid',
  'backup_needs_secret',
  'backup_too_new',
  'fingerprint_failed',
  'sync_not_paired',
  'data_damaged',
  'data_missing',
  'data_too_new',
  'upgrade_not_safe',
];

/** Every DataApi failure is one of these: a short code, never details or secrets. */
export class ApiError extends Error {
  readonly code: ApiErrorCode;

  constructor(code: ApiErrorCode) {
    super(code);
    this.name = 'ApiError';
    this.code = code;
  }
}

/** Turn whatever an adapter rejected with into an ApiError with a known code. */
export function toApiError(raw: unknown): ApiError {
  if (raw instanceof ApiError) return raw;
  if (typeof raw === 'string' && (KNOWN_CODES as readonly string[]).includes(raw)) {
    return new ApiError(raw as ApiErrorCode);
  }
  return new ApiError('unknown');
}

export interface DataApi {
  // ----- app and vault -----
  /** App name and version. Tauri: `app_info`. Phase 2: `GET /api/app-info`. */
  appInfo(): Promise<AppInfo>;
  /** First run, locked or unlocked. Tauri: `vault_status`. */
  vaultStatus(): Promise<VaultStatus>;
  /** First-run setup; resolves with the recovery key, shown once. Tauri: `vault_setup`. */
  vaultSetup(password: string): Promise<string>;
  /** The user confirmed they saved the recovery key. Tauri: `vault_confirm_recovery_saved`. */
  vaultConfirmRecoverySaved(): Promise<void>;
  /** Unlock with the password or the recovery key. Tauri: `unlock`. */
  unlock(secret: string, kind: SecretKind): Promise<UnlockOutcome>;
  /** True when today's PIN can open the app now (Quick unlock). */
  quickUnlockReady(today: IsoDate): Promise<boolean>;
  /** Unlock with today's PIN. A wrong PIN resolves with the tries left. */
  unlockWithPin(pin: string, today: IsoDate): Promise<PinOutcome>;
  /** Set today's PIN after a password unlock. */
  startQuickUnlock(pin: string, today: IsoDate): Promise<void>;
  /** Turn Quick unlock on (Settings → Security): checks the password, sets today's PIN. */
  enableQuickUnlock(password: string, pin: string, today: IsoDate): Promise<void>;
  /** End the PIN window now; locks then ask for the password. */
  endQuickUnlock(): Promise<void>;
  /** Close the data file and forget the key. Reload the page afterwards. Tauri: `lock`. */
  lock(): Promise<void>;
  /** Change the master password; needs the current one. Tauri: `change_password`. */
  changePassword(currentPassword: string, newPassword: string): Promise<void>;
  /** New password straight after a recovery-key unlock. Tauri: `set_new_password`. */
  setNewPassword(newPassword: string): Promise<void>;
  /** Make a new recovery key (needs the password); resolves with it, shown once. */
  regenerateRecoveryKey(password: string): Promise<string>;
  /**
   * Delete all local data (database and vault) so Shiftbook starts again at setup. Works
   * while locked. `confirm` must be the word in `DELETE_CONFIRM_WORD`. Tauri: `delete_all_data`.
   */
  deleteAllData(confirm: string): Promise<void>;

  // ----- backups (always encrypted) -----
  /**
   * Save a backup where the user chooses (a save dialog); `today` names the file. Resolves
   * with the file name, or null if cancelled. Tauri: `backup_now`.
   */
  backupNow(today: IsoDate): Promise<string | null>;
  /**
   * The automatic and safety backups, newest first. This and the three below also work on the
   * unlock screen after `unlock` rejected with `data_damaged` or `data_missing`, until `lock`.
   * Tauri: `list_backups`.
   */
  listBackups(): Promise<BackupFile[]>;
  /**
   * Choose a backup file to restore (an open dialog). Resolves with its name, or null if
   * cancelled; it is then the `PICKED_BACKUP` source. Tauri: `pick_backup_file`.
   */
  pickBackupFile(): Promise<string | null>;
  /**
   * Open a backup and say what it holds. A backup from another computer (or from before
   * Delete all data) rejects with `backup_needs_secret`: ask for the password or recovery
   * key it was made with and call again. Tauri: `check_backup`.
   */
  checkBackup(source: string, secret?: string, kind?: SecretKind): Promise<BackupSummary>;
  /**
   * Replace all data with the backup, after saving a safety copy of the current data. A data
   * file that is damaged or gone is replaced by a new one; the old file is kept.
   * Reload the page afterwards. Tauri: `restore_backup`.
   */
  restoreBackup(source: string, secret?: string, kind?: SecretKind): Promise<BackupSummary>;

  // ----- screenshot protection -----
  /** Allow screenshots/screen sharing for a while; resolves with the seconds. */
  allowCapture(): Promise<number>;
  /** Protect again now. */
  protectCapture(): Promise<void>;

  // ----- preferences -----
  loadPrefs(): Promise<Prefs>;
  /** Save one preference; resolves with all preferences after the change. */
  savePref(key: PrefKey, value: string): Promise<Prefs>;

  // ----- projects -----
  listProjects(): Promise<Project[]>;
  createProject(name: string, color: string | null): Promise<Project>;
  updateProject(id: string, input: ProjectInput): Promise<Project>;

  // ----- entries and tickets -----
  /** Live entries from `from` to `to`, inclusive. */
  listEntries(from: IsoDate, to: IsoDate): Promise<Entry[]>;
  /** `tickets` is pasted text; it is split like multi-paste. */
  createEntry(input: EntryInput, tickets: string): Promise<Entry>;
  updateEntry(id: string, input: EntryInput): Promise<Entry>;
  /** Add (or with a negative number take away) minutes. */
  addEntryMinutes(id: string, delta: number): Promise<Entry>;
  /**
   * Add work time on an entry, landing on `day` (today, or the day open on Day): the entry
   * itself when it's from that day, else that day's entry with the same title and project,
   * else a copy there. `created` means a copy was made (Undo deletes it). Tauri: `add_entry_time`.
   */
  addEntryTime(id: string, day: IsoDate, minutes: number): Promise<{ entry: Entry; created: boolean }>;
  /**
   * Log a jot as an entry on `date`: its title says what was done, the rest becomes the
   * entry's notes, ticket numbers become tickets; the jot moves to the archive. Tauri: `log_note`.
   */
  logNote(id: string, date: IsoDate, minutes: number): Promise<Entry>;
  /** The entry's notepad, saved as you type (blank clears it). */
  setEntryNotes(id: string, notes: string): Promise<Entry>;
  /**
   * The code an entry gets when none is chosen on it ("Use the usual code"), for the project
   * and category picked on the form. `id` is the entry being edited (null for a new one).
   * Tauri: `usual_code`.
   */
  usualCode(
    id: string | null,
    projectId: string | null,
    recurringId: string | null,
    category: string | null,
  ): Promise<ResolvedCode>;
  /**
   * Choose the timesheet code for several entries at once (the Timesheet's "Pick a code");
   * null goes back to the usual code. Tauri: `set_entry_codes`.
   */
  setEntryCodes(ids: string[], codeId: string | null): Promise<void>;
  /** One entry (for a window showing its notepad). */
  getEntry(id: string): Promise<Entry>;
  /** One entry becomes two that share its time (round 21). Tauri: `split_entry`. */
  splitEntry(id: string, split: SplitInput): Promise<SplitResult>;
  /** Whether to offer the wrap-up when locking or closing now: after the wrap-up time, with
   * something logged, once a day, and not once it's finished or put off. Tauri: `leave_offer`. */
  leaveOffer(today: IsoDate, now: number): Promise<LeaveOffer | null>;
  /** Make the next close of the window ask first (or not). A close uses it up.
   * Tauri: `set_leave_guard`. */
  setLeaveGuard(armed: boolean): Promise<void>;
  /** Close the window for good. Tauri: `close_window`. */
  closeWindow(): Promise<void>;
  /** Hear when a close was held back to offer the wrap-up. Returns how to stop listening. */
  onLeaveAsked(handler: () => void): () => void;
  /** What booking `from` to `to` off would do: work days with nothing logged get a
   * "Holiday" entry, weekends and logged days are skipped. Tauri: `time_off_plan`. */
  timeOffPlan(from: IsoDate, to: IsoDate): Promise<TimeOffPlan>;
  /** Book that plan. Tauri: `book_time_off`. */
  bookTimeOff(from: IsoDate, to: IsoDate): Promise<TimeOffBooked>;
  /** Book one day off whatever is on it, with the weekday's usual hours (8 h on a day
   * that has none). Tauri: `book_day_off`. */
  bookDayOff(date: IsoDate): Promise<TimeOffBooked>;
  /** Take a day off back: its "Holiday" entries are deleted. Returns their ids, for Undo.
   * Tauri: `unbook_day_off`. */
  unbookDayOff(date: IsoDate): Promise<string[]>;
  /** `other` goes into `keep`: time, notepad and tickets (same day only). Tauri: `merge_entries`. */
  mergeEntries(keep: string, other: string): Promise<MergeResult>;
  /** Undo a merge with what it returned. Tauri: `unmerge_entries`. */
  unmergeEntries(keep: string, other: string, minutes: number, notes: string | null, moved: string[]): Promise<Entry>;
  deleteEntry(id: string): Promise<void>;
  restoreEntry(id: string): Promise<Entry>;
  addEntryTickets(id: string, text: string): Promise<Entry>;
  removeTicket(ticketId: string): Promise<Entry>;
  /** Tick an entry's ticket done, or mark it still open. Tauri: `ticket_set_done`. */
  ticketSetDone(id: string, done: boolean): Promise<Entry>;
  /** Write an entry ticket's notepad (blank clears it). Tauri: `ticket_set_note`. */
  ticketSetNote(id: string, note: string): Promise<Entry>;
  /** Log work: tickets or words plus a time button, on `date`. */
  quickLog(date: IsoDate, text: string, minutes: number, addTo?: boolean | null): Promise<Logged>;
  /**
   * "Add to …?" (round 15): earlier work whose title the line's words are, when Log work
   * should ask before logging; null otherwise. Tauri: `same_work`.
   */
  sameWork(date: IsoDate, text: string): Promise<SameWork | null>;
  /** Ticket items with their time so far; with `numbers`, only those. Tauri: `items`. */
  items(numbers?: string[]): Promise<ItemSummary[]>;
  /** The Items view's tick: done everywhere, or reopened from `today`. Tauri: `item_set_done`. */
  itemSetDone(id: string, done: boolean, today: IsoDate): Promise<void>;

  // ----- capture -----
  /** What a capture line means (for the live chips). */
  parseCapture(text: string, today: IsoDate): Promise<Capture>;
  /** Several lines pasted into Log work, read one by one (round 21). Tauri: `capture_lines_of`. */
  captureLines(text: string, today: IsoDate): Promise<CaptureLines>;
  /** Log a capture line; it must contain hours. */
  captureLog(text: string, today: IsoDate): Promise<Logged>;

  // ----- Tickets tray -----
  trayDay(date: IsoDate): Promise<TrayDay>;
  trayAdd(date: IsoDate, text: string): Promise<TrayDay>;
  traySetMinutes(id: string, minutes: number): Promise<TrayDay>;
  /** A tray ticket's notepad (blank clears it). */
  traySetNote(id: string, note: string): Promise<TrayDay>;
  /** Put a note's words in a tray ticket's notepad (under what's there) and archive the note. */
  noteToTicket(note: string, id: string): Promise<TrayDay>;
  /** Tick a ticket done (also on the earlier days it came back on), or untick it: still open. */
  traySetDone(id: string, done: boolean): Promise<TrayDay>;
  /** The project a ticket's minutes count under (null = the day's "Tickets" entry). */
  traySetProject(id: string, projectId: string | null): Promise<TrayDay>;
  /** Count a tray ticket's time under a repeating thing (null: back to Tickets). Tauri: `tray_set_recurring`. */
  traySetRecurring(id: string, recurringId: string | null): Promise<TrayDay>;
  /** Work on a still-open ticket again on `date`: it joins that day's tray. */
  trayCarry(id: string, date: IsoDate): Promise<TrayDay>;
  /**
   * Keep a still-open ticket out of "Still open from before" until `until` (round 21), or wake
   * it now with null. `today` is the day it is done on; `date`'s tray comes back. Tauri: `tray_snooze`.
   */
  traySnooze(ticket: string, today: IsoDate, until: IsoDate | null, date: IsoDate): Promise<TrayDay>;
  /** One tray ticket, or null when it was taken out (for a window showing its notepad). */
  trayItem(id: string): Promise<TrayItem | null>;

  // ----- meetings and the bell -----
  meetingSeries(): Promise<MeetingSeries[]>;
  /** "Log 30m" on a meeting that just finished: an entry in its project, linked to the day's meeting note. */
  logMeeting(seriesId: string, today: IsoDate, minutes: number): Promise<Entry>;
  /** "Skip" on a meeting that just finished, or with `skip` false offer it again. */
  skipMeeting(seriesId: string, today: IsoDate, skip: boolean): Promise<void>;
  /** Add a series (`id` null) or change one. */
  saveMeetingSeries(id: string | null, input: SeriesInput): Promise<MeetingSeries>;
  /** Remove a series, or with `deleted` false bring it back (Undo). Its notes stay. */
  setMeetingSeriesDeleted(id: string, deleted: boolean): Promise<void>;
  /** The series' meeting note for `date`, made the first time it's asked for. */
  meetingNote(seriesId: string, date: IsoDate): Promise<Note>;
  /** What's coming up at `now` (minutes after local midnight on `today`). */
  bell(today: IsoDate, now: number): Promise<BellItem[]>;
  /** The pinned chips for the bottom bar, ones due to chase first. Tauri: `pins`. */
  pins(today: IsoDate): Promise<PinItem[]>;
  /** Every project at a glance for the Projects page (round 18). Tauri: `project_glances`. */
  projectGlances(today: IsoDate): Promise<ProjectGlance[]>;
  /** Pin an entry, ticket or note, or change its chase date (null clears it). Tauri: `pin`. */
  pin(kind: CardKind, id: string, chaseOn: IsoDate | null): Promise<void>;
  /** Take a chip off the bottom bar. Tauri: `unpin`. */
  unpin(kind: CardKind, id: string): Promise<void>;
  trayRemove(id: string): Promise<TrayDay>;
  trayRestore(id: string): Promise<TrayDay>;

  // ----- ribbon and timesheet -----
  /** The last four weeks up to the week of `today`. */
  ribbon(today: IsoDate): Promise<RibbonWeek[]>;
  /** The crib sheet for the week containing `date`. */
  weekSheet(date: IsoDate, today: IsoDate, groupBy: GroupBy | null): Promise<WeekSheet>;
  listTicks(weekStart: IsoDate): Promise<Tick[]>;
  setTick(weekStart: IsoDate, day: IsoDate, lineKey: string, done: boolean): Promise<void>;

  // ----- timesheet codes -----
  listTimesheetCodes(): Promise<TimesheetCode[]>;
  /** Adds when `id` is null, else updates. */
  saveTimesheetCode(id: string | null, input: CodeInput): Promise<TimesheetCode>;
  categoryCodes(): Promise<CategoryCode[]>;
  setCategoryCode(category: string, codeId: string | null): Promise<void>;
  /** Every kind of repeating thing with its code. Tauri: `kind_codes`. */
  kindCodes(): Promise<KindCode[]>;
  /** Tauri: `set_kind_code`; null removes it. */
  setKindCode(kind: string, codeId: string | null): Promise<void>;

  // ----- custom fields -----
  listCustomFields(): Promise<CustomField[]>;
  saveCustomField(id: string | null, input: FieldInput): Promise<CustomField>;
  deleteCustomField(id: string): Promise<void>;
  listCustomValues(recordId: string): Promise<CustomValue[]>;
  /** Resolves with the value as stored (blank clears it). */
  setCustomValue(fieldId: string, recordId: string, value: string): Promise<string>;

  // ----- inbox -----
  listInbox(): Promise<InboxItem[]>;
  addInbox(text: string): Promise<InboxItem>;
  setInboxDeleted(id: string, deleted: boolean): Promise<void>;

  // ----- the Desk (Canvas) -----
  /** Everything on the Desk: cards (bottom first), project areas, links and the timeline. Tauri: `canvas`.
   *  `width` is how wide the Desk is showing, in pixels at 100% (null when it isn't on screen):
   *  cards nobody has moved are laid out in rows that fit it. */
  canvas(today: IsoDate, width: number | null): Promise<DeskData>;
  /** Put a card where it was dropped, on top. Tauri: `canvas_move`. */
  canvasMove(kind: CardKind, id: string, x: number, y: number): Promise<void>;
  /** Put a project's area here, making it the first time. Tauri: `canvas_area`. */
  canvasArea(projectId: string, x: number, y: number, w: number, h: number): Promise<void>;
  /** Take a project's area off the Desk (the project and its cards stay). Tauri: `canvas_area_remove`. */
  canvasAreaRemove(projectId: string): Promise<void>;
  /** Fold a project's area up to its name and a count, or open it. */
  canvasAreaCollapse(projectId: string, collapsed: boolean): Promise<void>;
  /** Make a labelled box (`id` null) or change one; returns its id. */
  canvasLabelSave(id: string | null, label: string, x: number, y: number, w: number, h: number, collapsed: boolean): Promise<string>;
  /** Take a labelled box off the Desk (its cards stay), or put it back. */
  canvasLabelRemove(id: string, removed: boolean): Promise<void>;
  /** Drop a card on another (shown at `onto` x, y): they pile up, or it joins that pile. */
  canvasStack(card: CardRef, onto: CardRef, ontoX: number, ontoY: number): Promise<string>;
  canvasStackMove(id: string, x: number, y: number): Promise<void>;
  /** Name a pile; blank shows its count. */
  canvasStackRename(id: string, name: string): Promise<void>;
  /** Take a pile apart. */
  canvasStackDissolve(id: string): Promise<void>;
  /** File a card in a drawer (off the Desk). */
  canvasFile(card: CardRef, drawer: string): Promise<void>;
  /** File several cards in one drawer at once, all or nothing (Tidy up puts them in the
   *  Archive drawer, key `archive`). */
  canvasFileMany(cards: CardRef[], drawer: string): Promise<void>;
  /** File a whole pile; returns the cards filed. */
  canvasFileStack(id: string, drawer: string): Promise<CardRef[]>;
  /** Back on the Desk at x, y. */
  canvasUnfile(card: CardRef, x: number, y: number): Promise<void>;
  /** What's filed in a drawer, newest first. */
  canvasDrawer(drawer: string): Promise<CanvasCard[]>;
  /** Make a folder (`id` null) or rename one. */
  canvasFolderSave(id: string | null, name: string): Promise<{ id: string; name: string }>;
  /** Remove a folder (its cards show on the Desk while it's gone), or bring it back. */
  canvasFolderRemove(id: string, removed: boolean): Promise<void>;
  /** Tidy into stacks: pile loose cards by project. `width` as for `canvas()`. */
  canvasTidy(today: IsoDate, width: number | null): Promise<TidyResult>;
  /** One board's full screen (see `BoardData`). Tauri: `board`. */
  board(today: IsoDate, key: string): Promise<BoardData>;
  /** Put a card where it was dropped on a board's own canvas. Tauri: `board_move`. */
  boardMove(key: string, kind: CardKind, id: string, x: number, y: number): Promise<void>;
  /** Draw a link (`drawn`) or hide an automatic one. Tauri: `canvas_link`. */
  canvasLink(a: CardRef, b: CardRef, drawn: boolean): Promise<void>;
  /** Undo a drawn or hidden link. Tauri: `canvas_link_reset`. */
  canvasLinkReset(a: CardRef, b: CardRef): Promise<void>;

  // ----- saved responses -----
  /** Saved responses, in order. Tauri: `list_responses`. */
  listResponses(): Promise<SavedResponse[]>;
  /**
   * The saved responses ready to copy: {ticket} (when one is given), {date} and {name} (when
   * one is given) filled in. Tauri: `responses_for`.
   */
  responsesFor(ticket: string | null, today: IsoDate, name: string | null): Promise<FilledResponse[]>;
  /**
   * Hand one of a ticket's links to the user's own browser (round 21). Only a link that the
   * user's link fields build for that ticket is opened; anything else is refused. Tauri:
   * `open_ticket_link`. (A web build can open the same link in a new tab.)
   */
  openTicketLink(ticket: string, url: string): Promise<void>;
  /** Replace the list (rows with no message dropped, at most 30). Tauri: `save_responses`. */
  saveResponses(items: ResponseInput[]): Promise<SavedResponse[]>;

  // ----- next up -----
  /** The wrap-up's "next up" list, in order. */
  nextUp(): Promise<NextUpItem[]>;
  /**
   * "Bring up…": the card comes up first on `on` (moved to the next work day if it isn't
   * one), or without `on` on the next work day after `today`.
   */
  bringUp(today: IsoDate, kind: CardKind, id: string, title: string, on?: IsoDate): Promise<NextUpItem>;
  /** The tickets in text pasted on the Desk, or null when it isn't only tickets. */
  pastedTickets(text: string): Promise<string[] | null>;
  /** The day Find's text names ("fri", "last friday", "12 oct"), or null. */
  findDay(text: string, today: IsoDate): Promise<IsoDate | null>;
  /** "Copy for stand-up": the last day with work, then what you start with today. */
  standup(today: IsoDate): Promise<string>;
  /** The days "Bring up…" offers from `today`: a few work days and next week's first. */
  bringUpDays(today: IsoDate): Promise<IsoDate[]>;
  /** Every card with a follow-up day (round 15). Tauri: `follow_ups`. */
  followUps(): Promise<FollowUp[]>;
  /** How long each still-open ticket has been open, longest first (round 21). Tauri: `ticket_ages`. */
  ticketAges(today: IsoDate): Promise<OpenAge[]>;
  /** "No follow-up" on a card. Tauri: `clear_follow_up`. */
  clearFollowUp(kind: CardKind, id: string): Promise<void>;
  /** Replace the list (blank lines dropped, at most 7); an empty list clears it. */
  setNextUp(items: string[]): Promise<NextUpItem[]>;
  tickNextUp(id: string, done: boolean): Promise<void>;
  /**
   * The "Where was I?" card for this return, or null when it shouldn't show (a short
   * break) or there's nothing to pick up. Tauri: `where_was_i`.
   */
  whereWasI(today: IsoDate, trigger: ResumeTrigger, awayMinutes: number): Promise<ResumeCard | null>;

  // ----- timer -----
  /**
   * What Stop offers to add for `seconds` counted, given the quiet stretches (seconds)
   * noticed while it ran. Tauri: `timer_offer`.
   */
  timerOffer(seconds: number, quiet: number[]): Promise<TimerOffer>;
  /**
   * Phone: after `seconds` in the background with the timer running, the minutes to ask
   * about ("count it?"), or null when it's short enough to just count. Tauri: `timer_away_question`.
   */
  timerAwayQuestion(seconds: number): Promise<number | null>;

  // ----- phone (round 15); on a computer these do nothing -----
  /** Why the phone opened Shiftbook (shared text, a shortcut, the tile, a nudge), once. Tauri: `phone_launch`. */
  phoneLaunch(): Promise<PhoneLaunch | null>;
  /** Seconds in the background since `phoneTimerAway(true, …)`, then forgotten. Tauri: `phone_away_seconds`. */
  phoneAwaySeconds(): Promise<number>;
  /** Show the running timer in the notification and the tile (or take it away). Tauri: `phone_timer_away`. */
  phoneTimerAway(on: boolean, seconds: number): Promise<void>;
  /** May Shiftbook notify? Asks the user the first time (Android 13 on). Tauri: `phone_allow_notifications`. */
  phoneAllowNotifications(): Promise<boolean>;
  /** Plan the next due reminder and wrap-up nudge. Tauri: `plan_nudges`. */
  planNudges(today: IsoDate, now: number): Promise<void>;
  // ----- sync files: swapping changes between a phone and a computer -----
  /** When this device last made or brought in a sync file, or null. Tauri: `last_swap`. */
  lastSwap(): Promise<string | null>;
  /** Make a sync file where the user picks; its name, or null if cancelled. Tauri: `make_sync_file`. */
  makeSyncFile(today: IsoDate): Promise<string | null>;
  /** Pick a sync file from the other device; its name, or null. Tauri: `pick_sync_file`. */
  pickSyncFile(): Promise<string | null>;
  /**
   * What bringing the picked sync file in would do; changes nothing. Rejects with
   * `backup_needs_secret` when it needs the other device's password or recovery key.
   * Tauri: `check_sync_file`.
   */
  checkSyncFile(secret?: string, kind?: SecretKind): Promise<SyncReport>;
  /** Bring its changes in, after a safety backup. Reload afterwards. Tauri: `bring_in_sync_file`. */
  bringInSyncFile(secret?: string, kind?: SecretKind): Promise<SyncReport>;

  /** Fingerprint unlock: possible here, turned on, and working now. Tauri: `fingerprint_status`. */
  fingerprintStatus(): Promise<FingerprintStatus>;
  /** Turn fingerprint unlock on (checks the password, then asks for a fingerprint). Tauri: `fingerprint_on`. */
  fingerprintOn(password: string): Promise<void>;
  /** Tauri: `fingerprint_off`. */
  fingerprintOff(): Promise<void>;
  /** Unlock with a fingerprint; the password never comes to the page. Tauri: `fingerprint_unlock`. */
  fingerprintUnlock(): Promise<UnlockOutcome>;

  // ----- notes -----
  /**
   * Notes of one kind (null for all) that match `query` (blank for all). Moves notes that
   * auto-archive says are due first.
   */
  listNotes(query: string, kind: NoteKind | null, includeArchived: boolean): Promise<NoteList>;
  getNote(id: string): Promise<Note>;
  createNote(note: NoteInput): Promise<Note>;
  /** What today's note starts with before anything is typed: the day's meetings and what
   * was brought up for it (each can be switched off), or ''. Tauri: `daily_note_start`. */
  dailyNoteStart(today: IsoDate): Promise<string>;
  /** The day's Daily note (titled "Daily · Mon 19 Oct 2026"), or null. Tauri: `daily_note`. */
  dailyNote(date: IsoDate): Promise<Note | null>;
  /** Write the day's Daily note, creating it once something is typed. Tauri: `save_daily_note`. */
  saveDailyNote(date: IsoDate, body: string): Promise<Note | null>;
  updateNote(id: string, note: NoteInput): Promise<Note>;
  /** Archive, or Bring back. */
  setNoteArchived(id: string, archived: boolean): Promise<void>;
  /** Keep out of auto-archive, or let it move again. */
  setNoteKeep(id: string, keep: boolean): Promise<void>;
  setNoteDeleted(id: string, deleted: boolean): Promise<void>;
  /** Use as template, or back to a plain MOP. */
  setNoteTemplate(id: string, template: boolean): Promise<void>;
  /** Keep what's ticked off in Checklist mode; an empty list clears it for a fresh run. */
  setNoteTicks(id: string, ticks: string[]): Promise<Note>;
  /** A new MOP from a template, its `{{blanks}}` filled (empty ones stay). Blank title uses the template's. */
  noteFromTemplate(id: string, title: string, values: { name: string; value: string }[]): Promise<Note>;
  /** The `{{blanks}}` in a template's text, in order. */
  mopBlanks(text: string): Promise<string[]>;
  /** Each line of a MOP with its tick and whether it is crossed out. */
  mopChecklist(text: string, ticks: string[]): Promise<CheckLine[]>;
  /** Copy files in as encrypted MOPs or templates; the files themselves are untouched. */
  importMops(files: MopFile[]): Promise<MopImport>;
  /** Save a MOP as a plain (not encrypted) text file; the file name, or null if cancelled. */
  saveMopFile(id: string): Promise<string | null>;

  // ----- MOPs on tickets (round 18) -----
  /** Templates for a ticket, recently used and its project's first. Tauri: `mop_templates`. */
  mopTemplates(ticket: string): Promise<MopTemplate[]>;
  /** Make a MOP for a ticket from a template (with its blanks), a wiki page (copied) or blank.
   *  A ticket not in Shiftbook yet is made and put on `today`'s tray. */
  attachMop(ticket: string, templateId: string | null, pageId: string | null, values: [string, string][], title: string, today: IsoDate): Promise<Note>;
  /** MOPs on tickets, newest first; only `ticket`'s when given. Tauri: `mop_runs`. */
  mopRuns(ticket: string | null): Promise<MopRun[]>;
  /** One MOP's run, or null for a note that isn't on a ticket. Tauri: `mop_run`. */
  mopRun(id: string): Promise<MopRun | null>;
  /** Put a MOP written on its own on a ticket (made if new). A ticket on no day goes on
   *  `today`'s Tickets tray in the same step, and the answer is true. Tauri: `mop_link`. */
  mopLink(id: string, ticket: string, today: IsoDate): Promise<boolean>;
  /** Give a ticket a new number, keeping its notepad, MOPs, time and days; whole mentions of
   *  the old number in its MOPs change too. `remember` keeps the old number with it (false
   *  to undo). Rejects with `duplicate` when the number is another ticket's. Returns the new
   *  number as stored. Tauri: `ticket_renumber`. */
  ticketRenumber(from: string, to: string, remember: boolean): Promise<string>;
  /** Tickets that had other numbers before. Tauri: `ticket_old_numbers`. */
  ticketOldNumbers(): Promise<OldNumbers[]>;
  mopSetStatus(id: string, status: MopStatus): Promise<void>;
  /** The change window's day and start (minutes after midnight), or nulls to clear it. */
  mopSetWindow(id: string, on: IsoDate | null, at: number | null): Promise<void>;
  /** Tick lines off, keeping when each was ticked. Tauri: `mop_tick`. */
  mopTick(id: string, ticks: string[]): Promise<Note>;
  /** Write what was seen at one step (blank takes it away), for the run log. Tauri: `mop_set_seen`. */
  mopSetSeen(id: string, key: string, text: string): Promise<void>;

  // ----- the wiki (round 18) -----
  /** The side list: spaces with their pages, pages in no space, and templates. Tauri: `wiki`. */
  wiki(): Promise<WikiList>;
  /** One page with its trail, the pages under it and what links to it. Tauri: `wiki_page`. */
  wikiPage(id: string): Promise<WikiPage>;
  /** The wiki page a [[link]] points at (ignoring case), or null. Tauri: `wiki_page_by_title`. */
  wikiPageByTitle(title: string): Promise<string | null>;
  /** Make a space (null id) or rename one; its id. Tauri: `wiki_space_save`. */
  wikiSpaceSave(id: string | null, name: string, color: string | null): Promise<string>;
  /** Remove a space; its pages stay, in no space. Tauri: `wiki_space_delete`. */
  wikiSpaceDelete(id: string): Promise<void>;
  /** Put a page in a space (null: none), under a page or at the top (null). Tauri: `wiki_place`. */
  wikiPlace(id: string, spaceId: string | null, parentId: string | null, position: number | null): Promise<void>;
  /** A page's earlier versions, newest first. Tauri: `note_versions`. */
  noteVersions(id: string): Promise<NoteVersion[]>;
  /** Write a space (null: pages in no space) as Markdown files in a new folder where the user
   *  chooses; the folder's name, or null if cancelled. Not encrypted (warn first). */
  exportWikiSpace(spaceId: string | null, name: string): Promise<string | null>;

  // ----- find -----
  /** Entries, Inbox scraps, notes and the given command names that match `query`. */
  search(query: string, today: IsoDate, commands: string[]): Promise<SearchResult>;

  // ----- repeating things (round 15) -----
  /** Every repeating thing, most urgent first. Tauri: `recurring_list`. */
  recurring(today: IsoDate): Promise<Recurring[]>;
  /** Add one (`id` null) or change one. Tauri: `recurring_save`. */
  saveRecurring(id: string | null, input: RecurringInput): Promise<void>;
  /** Mark done on `date` (a tick on that day). Tauri: `recurring_done`. */
  recurringDone(id: string, date: IsoDate): Promise<MarkedDone>;
  /** It was renewed on `date` and now runs to `expires`. Tauri: `recurring_renewed`. */
  recurringRenewed(id: string, expires: IsoDate, date: IsoDate): Promise<MarkedDone>;
  /** Its past renewals (or past times), newest first. Tauri: `recurring_history`. */
  recurringHistory(id: string): Promise<PastTime[]>;
  /** Take back a Mark done. Tauri: `recurring_undo`. */
  recurringUndo(marked: MarkedDone): Promise<void>;
  setRecurringDeleted(id: string, deleted: boolean): Promise<void>;
  /** The form's pickers: frequencies and the kinds that show. Tauri: `recurring_choices`. */
  recurringChoices(): Promise<{ frequencies: Frequency[]; kinds: string[] }>;

  // ----- lists (round 15) -----
  lists(): Promise<ShopList[]>;
  /** Make a list; `items` one per line. */
  createList(title: string, items: string): Promise<ShopList>;
  renameList(id: string, title: string): Promise<ShopList>;
  setListDeleted(id: string, deleted: boolean): Promise<void>;
  /** Add items, one per line. */
  addListItems(id: string, text: string): Promise<ShopList>;
  listItemDone(itemId: string, done: boolean): Promise<ShopList>;
  listItemText(itemId: string, text: string): Promise<ShopList>;
  listItemDeleted(itemId: string, deleted: boolean): Promise<ShopList>;
  /** Untick every item, keep them all. */
  resetList(id: string): Promise<ShopList>;

  // ----- Work / Home / Both (round 15) -----
  /** Pick what Shiftbook is for; puts that mode's defaults in place. Tauri: `set_use_mode`. */
  setUseMode(mode: UseMode): Promise<Prefs>;
  /** What came due since Shiftbook was last open; remembers today. Tauri: `while_away`. */
  whileAway(today: IsoDate, now: number): Promise<AwayList>;
}
