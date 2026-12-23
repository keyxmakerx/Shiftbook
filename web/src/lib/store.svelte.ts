// The unlocked app's shared state. Everything comes from DataApi; numbers and rules are
// computed by the app (crates/core), this file only keeps the latest answers.

import { api } from './api';
import type {
  CustomField,
  Entry,
  InboxItem,
  OpenAge,
  PrefKey,
  ResumeCard,
  ResumeTrigger,
  Prefs,
  Project,
  RibbonDay,
  RibbonWeek,
  TimesheetCode,
  TrayDay,
} from './api';
import { toIso } from './format';
import { phone } from './phone.svelte';
import { tabsFor, viewsFor, type SettingsSection, type View } from './keys';
import { errorMessage } from './messages';
import { useMopWord } from './notes';
import { setMotion } from './motion';
import { toast } from './toast.svelte';
import { hasTimesheet, wordsFor, type Words } from './words';
import { DEFAULT_TIME_BUTTONS } from './api/generated/constants';

export const app = $state({
  ready: false,
  today: toIso(new Date()),
  selected: toIso(new Date()),
  view: 'desk' as View,
  /** Which part of the Items view shows (round 15). */
  itemsTab: 'open' as 'open' | 'follow' | 'done',
  /** The Tickets page's project filter: 'all', 'none' or a project id (set by the Projects page). */
  itemsProject: 'all' as string,
  /** What's typed in the Tickets page's find box (set by "Go to the ticket"). */
  itemsFind: '',
  /** The view we came from, for the direction of the slide. */
  previousView: 'desk' as View,
  prefs: null as Prefs | null,
  projects: [] as Project[],
  codes: [] as TimesheetCode[],
  fields: [] as CustomField[],
  ribbon: [] as RibbonWeek[],
  entries: [] as Entry[],
  tray: null as TrayDay | null,
  inbox: [] as InboxItem[],
  /** Entry open in the details drawer. */
  drawer: null as string | null,
  captureOpen: false,
  /** The Organise menu in the ribbon (round 18). */
  organiseOpen: false,
  /** The wiki page to show (round 18), bumped by `openWiki`. */
  wikiOpen: { id: null as string | null, edit: false, serial: 0 },
  /** Bumped to ask Log work to take focus, with optional text to put in it, and the Desk spot
   * of the card it came from (an Inbox scrap), so the entry it makes shows there. */
  logFocus: {
    serial: 0,
    text: '',
    spot: null as { x: number; y: number } | null,
    /** Log the text with this many minutes straight away (the Now card's time buttons). */
    minutes: null as number | null,
    /** Called once the text has been logged (straight away, or after a time is picked). */
    then: null as (() => void) | null,
  },
  /** The date the wrap-up was finished or put off, so it stays away until tomorrow. */
  wrapupClosed: '',
  /** The date "Wrap up the day" was asked for in Find, so the wrap-up shows before its time. */
  wrapupNow: '',
  /** "Just today" on the Desk (round 15): cards from other days fade. */
  justToday: false,
  /** Something Find asked the Desk to do once it shows. */
  deskAsk: null as 'fit' | null,
  /** Entry to flash after it changed. */
  flash: { id: '', serial: 0 },
  /**
   * Bumped by `refresh()` after anything changes. Screens and windows that load their own
   * data (Items, drawers, floating windows) watch it to load again, so a change made in one
   * place shows everywhere.
   */
  changed: 0,
  /** The "Where was I?" card on the Desk, while it's showing. */
  resume: null as ResumeCard | null,
  /** The "Now" card (round 21): what Carry on started, and when, until it is logged or
   *  switched away from. It keeps the rest of the list. */
  now: null as { card: ResumeCard; startedAt: number } | null,
  /** "Later" was pressed: no more "Where was I?" until the next unlock. */
  resumeLater: false,
  /** A note for the Notes view to open (from Find or New note), bumped by `openNote`. */
  noteOpen: { id: null as string | null, serial: 0 },
  /** The Settings section to open next time Settings shows. */
  settingsSection: 'look' as SettingsSection,
  /** The days "Come back on…" offers from today, the next work day first. */
  bringUpDays: [] as string[],
  /** The day each thing comes back, keyed `kind:id`, or `ticket:NUMBER` for an open ticket. */
  followUps: {} as Record<string, string>,
  /** How long each still-open ticket has been open, by its number in lower case. */
  ages: {} as Record<string, OpenAge>,
});

/** The time buttons everyone starts with (core's `DEFAULT_TIME_BUTTONS`). */
export const DEFAULT_TIMES = DEFAULT_TIME_BUTTONS;

/** The time buttons in Log work and on jots (Settings → Your day). */
export function timeButtons(): number[] {
  return app.prefs?.timeButtons ?? DEFAULT_TIMES;
}

/**
 * The "time on it so far?" choices for tickets: your own time buttons, or with the defaults
 * the usual list that starts at 5 minutes.
 */
export function ticketTimes(): number[] {
  const own = timeButtons();
  return own.join() === DEFAULT_TIMES.join() ? [5, ...DEFAULT_TIMES] : own;
}

/** Run an API call; on failure show a plain message and resolve undefined. */
export async function attempt<T>(work: () => Promise<T>): Promise<T | undefined> {
  try {
    return await work();
  } catch (e) {
    toast(errorMessage(e));
    return undefined;
  }
}

export function projectById(id: string | null | undefined): Project | undefined {
  return id ? app.projects.find((p) => p.id === id) : undefined;
}

export function projectColor(id: string | null | undefined): string {
  return projectById(id)?.color ?? 'var(--none)';
}

export function projectName(id: string | null | undefined): string {
  return projectById(id)?.name ?? 'No project';
}

export function ribbonDay(iso: string): RibbonDay | undefined {
  for (const week of app.ribbon) {
    const day = week.days.find((d) => d.date === iso);
    if (day) return day;
  }
  return undefined;
}

export function ribbonWeekOf(iso: string): RibbonWeek | undefined {
  return app.ribbon.find((w) => w.days.some((d) => d.date === iso));
}

export function flashEntry(id: string): void {
  app.flash = { id, serial: app.flash.serial + 1 };
}

/** Apply theme, motion and accent to the page. */
export function applyPrefs(prefs: Prefs): void {
  const root = document.documentElement;
  if (prefs.theme === 'system') delete root.dataset.theme;
  else root.dataset.theme = prefs.theme;
  root.dataset.motion = prefs.motion;
  root.style.setProperty('--m', prefs.motion === 'lively' ? '1.35' : '1');
  if (prefs.accent) root.style.setProperty('--accent', prefs.accent);
  else root.style.removeProperty('--accent');
  // Text size is applied by the desktop app as webview zoom when prefs load or change.
  setMotion(prefs.motion);
}

/** Save one preference and apply the result. */
export async function savePref(key: PrefKey, value: string): Promise<Prefs | undefined> {
  const p = await attempt(() => api.savePref(key, value));
  if (!p) return undefined;
  app.prefs = p;
  applyPrefs(p);
  // Targets and the week start decide which days "Come back on…" offers.
  void refreshBringUpDays();
  return p;
}

export async function refreshBringUpDays(): Promise<void> {
  app.bringUpDays = (await attempt(() => api.bringUpDays(app.today))) ?? [];
}

export async function refreshDay(): Promise<void> {
  const day = app.selected;
  const [entries, tray] = await Promise.all([api.listEntries(day, day), api.trayDay(day)]);
  // Another day was picked while this one loaded: its own load fills the lists.
  if (day !== app.selected) return;
  app.entries = entries;
  app.tray = tray;
}

export async function refreshRibbon(): Promise<void> {
  app.ribbon = await api.ribbon(app.today);
}

/** After a change: reload the selected day and the ribbon, and tell everything else. */
export async function refresh(): Promise<void> {
  await attempt(() => Promise.all([refreshDay(), refreshRibbon()]));
  app.changed++;
}

export async function refreshProjects(): Promise<void> {
  app.projects = await api.listProjects();
}

export async function refreshInbox(): Promise<void> {
  app.inbox = await api.listInbox();
}

export async function loadAll(): Promise<void> {
  app.today = toIso(new Date());
  const [prefs, projects, codes, fields, inbox] = await Promise.all([
    api.loadPrefs(),
    api.listProjects(),
    api.listTimesheetCodes(),
    api.listCustomFields(),
    api.listInbox(),
  ]);
  app.prefs = prefs;
  applyPrefs(prefs);
  app.projects = projects;
  app.codes = codes;
  app.fields = fields;
  app.inbox = inbox;
  await Promise.all([refreshDay(), refreshRibbon(), refreshBringUpDays()]);
  app.ready = true;
}

/** Go to Notes and open a note there, or with `null` start a new one. */
export function openNote(id: string | null): void {
  app.noteOpen = { id, serial: app.noteOpen.serial + 1 };
  setView('notes');
}

/** Open a page in the wiki (round 18); `edit` opens it ready to type. */
export function openWiki(id: string | null, edit = false): void {
  app.wikiOpen = { id, edit, serial: app.wikiOpen.serial + 1 };
  setView('wiki');
}

/** Every view in this mode (tabs, the Organise menu, Settings). */
export function shownViews(): readonly View[] {
  return viewsFor(hasTimesheet(app.prefs), phone.on);
}

/** The tabs in this mode (round 18: where you work). */
export function shownTabs(): readonly View[] {
  return tabsFor(hasTimesheet(app.prefs));
}

/** The words for what Shiftbook is for (round 15). */
export function words(): Words {
  return wordsFor(app.prefs?.useMode);
}

useMopWord(() => words().mop);

function show(view: View): void {
  if (view === app.view) return;
  app.previousView = app.view;
  app.view = view;
  app.drawer = null;
}

/** Go to a view. The Desk opens on today, so time never lands on another day by surprise;
 *  `openDay` is the way to another one. */
export function setView(view: View): void {
  const arriving = view === 'desk' && app.view !== 'desk';
  show(view);
  if (arriving && app.selected !== app.today) void selectDay(app.today);
}

/** True where a day's work is logged: the Desk (its panel), or Day on a phone. */
export function onDayView(): boolean {
  return app.view === 'desk' || app.view === 'day';
}

/** Open a day where it is logged: in the Desk's panel, or on Day on a phone. */
export async function openDay(iso: string): Promise<void> {
  show(phone.on ? 'day' : 'desk');
  await selectDay(iso);
}

export async function selectDay(iso: string): Promise<void> {
  app.selected = iso > app.today ? app.today : iso;
  await attempt(refreshDay);
}

/** Replace one entry in the day list after it changed (or add it). */
export function putEntry(entry: Entry): void {
  if (entry.date !== app.selected) return;
  const i = app.entries.findIndex((e) => e.id === entry.id);
  if (i >= 0) app.entries[i] = entry;
  else app.entries.push(entry);
}

export function focusLog(text = '', spot: { x: number; y: number } | null = null, then: (() => void) | null = null): void {
  // Log work is on the Desk, and on a phone on Day too; stay on whichever is open.
  if (!onDayView()) setView('desk');
  app.logFocus = { serial: app.logFocus.serial + 1, text, spot, minutes: null, then };
}

/**
 * Have Log work log `text` with `minutes` now, as if it was typed there and the time button
 * pressed (so "Add to …?" is still asked); `then` runs once it is logged.
 */
export function logNow(text: string, minutes: number, then: () => void): void {
  if (!onDayView()) setView('desk');
  app.logFocus = { serial: app.logFocus.serial + 1, text, spot: null, minutes, then };
}

/** Ask whether "Where was I?" should show for this return, and show it. */
export async function checkResume(trigger: ResumeTrigger, awayMinutes = 0): Promise<void> {
  // Not while the Now card is up: it already says what you're on.
  if (app.resumeLater || app.now) return;
  const card = await api.whereWasI(app.today, trigger, awayMinutes).catch(() => null);
  if (card && !app.resumeLater && !app.now) app.resume = card;
}

/** Move to the new date when the day changes while Shiftbook is open. True if it changed. */
export async function rollDay(): Promise<boolean> {
  const now = toIso(new Date());
  if (now === app.today) return false;
  const wasToday = app.selected === app.today;
  app.today = now;
  if (wasToday) app.selected = now;
  await Promise.all([refresh(), refreshBringUpDays()]);
  return true;
}
