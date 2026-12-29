// Phase 1 implementation of DataApi. This is the ONLY file in web/ allowed to import
// from @tauri-apps/* (CLAUDE.md rule 1). Argument names are camelCase here; Tauri maps
// them to the commands' snake_case parameters.
import { invoke } from '@tauri-apps/api/core';
import { toApiError } from './DataApi';
import type {
  AwayList,
  Frequency,
  CaptureLines,
  ComeBackKind,
  FollowUp,
  LeaveOffer,
  MergeResult,
  TimeOffBooked,
  TimeOffPlan,
  SplitInput,
  SplitResult,
  OpenAge,
  ItemSummary,
  Logged,
  SameWork,
  MarkedDone,
  PastTime,
  Recurring,
  RecurringInput,
  ShopList,
  UseMode,
  AppInfo,
  BackupFile,
  BackupSummary,
  Capture,
  PhoneLaunch,
  FingerprintStatus,
  SyncReport,
  CategoryCode,
  KindCode,
  CodeInput,
  CustomField,
  CustomValue,
  DataApi,
  Entry,
  Draft,
  EntryChanges,
  EntryInput,
  FieldInput,
  GroupBy,
  NextUpItem,
  MeetingSeries,
  SeriesInput,
  BellItem,
  TrayItem,
  CardRef,
  BoardData,
  DeskData,
  PinItem,
  ProjectGlance,
  WikiList,
  MopRun,
  OldNumbers,
  MopStatus,
  MopTemplate,
  WikiPage,
  NoteVersion,
  PinOutcome,
  CardKind,
  CanvasCard,
  Note,
  CheckLine,
  MopFile,
  MopImport,
  NoteChanges,
  NoteInput,
  NoteKind,
  NoteList,
  ResponseInput,
  FilledResponse,
  SavedResponse,
  ResumeCard,
  ResumeTrigger,
  SearchResult,
  IsoDate,
  PrefKey,
  ResolvedCode,
  Prefs,
  Project,
  ProjectInput,
  RibbonWeek,
  SecretKind,
  Tick,
  TimerOffer,
  TimesheetCode,
  TrayDay,
  UnlockOutcome,
  VaultStatus,
  WeekSheet,
} from './DataApi';

/** Call a command; any rejection becomes an ApiError with a short code. */
async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (raw) {
    throw toApiError(raw);
  }
}

export class TauriApi implements DataApi {
  appInfo(): Promise<AppInfo> {
    return call('app_info');
  }
  vaultStatus(): Promise<VaultStatus> {
    return call('vault_status');
  }
  vaultSetup(password: string): Promise<string> {
    return call('vault_setup', { password });
  }
  vaultConfirmRecoverySaved(): Promise<void> {
    return call('vault_confirm_recovery_saved');
  }
  unlock(secret: string, kind: SecretKind): Promise<UnlockOutcome> {
    return call('unlock', { secret, kind });
  }
  quickUnlockReady(today: IsoDate): Promise<boolean> {
    return call('quick_unlock_ready', { today });
  }
  unlockWithPin(pin: string, today: IsoDate): Promise<PinOutcome> {
    return call('unlock_with_pin', { pin, today });
  }
  startQuickUnlock(pin: string, today: IsoDate): Promise<void> {
    return call('start_quick_unlock', { pin, today });
  }
  enableQuickUnlock(password: string, pin: string, today: IsoDate): Promise<void> {
    return call('enable_quick_unlock', { password, pin, today });
  }
  endQuickUnlock(): Promise<void> {
    return call('end_quick_unlock');
  }
  lock(): Promise<void> {
    return call('lock');
  }
  changePassword(currentPassword: string, newPassword: string): Promise<void> {
    return call('change_password', { currentPassword, newPassword });
  }
  setNewPassword(newPassword: string): Promise<void> {
    return call('set_new_password', { newPassword });
  }
  regenerateRecoveryKey(password: string): Promise<string> {
    return call('regenerate_recovery_key', { password });
  }
  deleteAllData(confirm: string): Promise<void> {
    return call('delete_all_data', { confirm });
  }

  backupNow(today: IsoDate): Promise<string | null> {
    return call('backup_now', { today });
  }
  listBackups(): Promise<BackupFile[]> {
    return call('list_backups');
  }
  pickBackupFile(): Promise<string | null> {
    return call('pick_backup_file');
  }
  checkBackup(source: string, secret?: string, kind?: SecretKind): Promise<BackupSummary> {
    return call('check_backup', { source, secret: secret ?? null, kind: kind ?? null });
  }
  restoreBackup(source: string, secret?: string, kind?: SecretKind): Promise<BackupSummary> {
    return call('restore_backup', { source, secret: secret ?? null, kind: kind ?? null });
  }

  allowCapture(): Promise<number> {
    return call('allow_capture');
  }
  protectCapture(): Promise<void> {
    return call('protect_capture');
  }

  loadPrefs(): Promise<Prefs> {
    return call('load_prefs');
  }
  savePref(key: PrefKey, value: string): Promise<Prefs> {
    return call('save_pref', { key, value });
  }

  listProjects(): Promise<Project[]> {
    return call('list_projects');
  }
  createProject(name: string, color: string | null): Promise<Project> {
    return call('create_project', { name, color });
  }
  updateProject(id: string, input: ProjectInput): Promise<Project> {
    return call('update_project', { id, input });
  }

  listEntries(from: IsoDate, to: IsoDate): Promise<Entry[]> {
    return call('list_entries', { from, to });
  }
  createEntry(input: EntryInput, tickets: string): Promise<Entry> {
    return call('create_entry', { input, tickets });
  }
  updateEntry(id: string, changes: EntryChanges): Promise<Entry> {
    return call('update_entry', { id, changes });
  }
  setEntryNotes(id: string, notes: string, was: string | null): Promise<Entry> {
    return call('set_entry_notes', { id, notes, was });
  }
  usualCode(
    id: string | null,
    projectId: string | null,
    recurringId: string | null,
    category: string | null,
  ): Promise<ResolvedCode> {
    return call('usual_code', { id, projectId, recurringId, category });
  }
  setEntryCodes(ids: string[], codeId: string | null): Promise<void> {
    return call('set_entry_codes', { ids, codeId });
  }
  getEntry(id: string): Promise<Entry> {
    return call('get_entry', { id });
  }
  addEntryMinutes(id: string, delta: number): Promise<Entry> {
    return call('add_entry_minutes', { id, delta });
  }  addEntryTime(id: string, day: IsoDate, minutes: number): Promise<{ entry: Entry; created: boolean }> {
    return call('add_entry_time', { id, day, minutes });
  }  logNote(id: string, date: IsoDate, minutes: number): Promise<Entry> {
    return call('log_note', { id, date, minutes });
  }


  splitEntry(id: string, split: SplitInput): Promise<SplitResult> {
    return call('split_entry', { id, split });
  }
  leaveOffer(today: IsoDate, now: number): Promise<LeaveOffer | null> {
    return call('leave_offer', { today, now });
  }
  setLeaveGuard(armed: boolean): Promise<void> {
    return call('set_leave_guard', { armed });
  }
  closeWindow(): Promise<void> {
    return call('close_window');
  }
  onLeaveAsked(handler: () => void): () => void {
    // The app raises this on the window when it holds a close back (see lib.rs).
    const heard = () => handler();
    window.addEventListener('shiftbook:leave-asked', heard);
    return () => window.removeEventListener('shiftbook:leave-asked', heard);
  }
  timeOffPlan(from: IsoDate, to: IsoDate): Promise<TimeOffPlan> {
    return call('time_off_plan', { from, to });
  }
  bookTimeOff(from: IsoDate, to: IsoDate): Promise<TimeOffBooked> {
    return call('book_time_off', { from, to });
  }
  bookDayOff(date: IsoDate): Promise<TimeOffBooked> {
    return call('book_day_off', { date });
  }
  unbookDayOff(date: IsoDate): Promise<string[]> {
    return call('unbook_day_off', { date });
  }
  mergeEntries(keep: string, other: string): Promise<MergeResult> {
    return call('merge_entries', { keep, other });
  }
  unmergeEntries(keep: string, other: string, minutes: number, notes: string | null, merged: string | null, moved: string[]): Promise<Entry> {
    return call('unmerge_entries', { keep, other, minutes, notes, merged, moved });
  }
  deleteEntry(id: string): Promise<void> {
    return call('delete_entry', { id });
  }
  restoreEntry(id: string): Promise<Entry> {
    return call('restore_entry', { id });
  }
  addEntryTickets(id: string, text: string): Promise<Entry> {
    return call('add_entry_tickets', { id, text });
  }
  removeTicket(ticketId: string): Promise<Entry> {
    return call('remove_ticket', { id: ticketId });
  }  ticketSetDone(id: string, done: boolean): Promise<Entry> {
    return call('ticket_set_done', { id, done });
  }
  ticketSetNote(id: string, note: string, was: string | null): Promise<Entry> {
    return call('ticket_set_note', { id, note, was });
  }

  quickLog(date: IsoDate, text: string, minutes: number, addTo: boolean | null = null): Promise<Logged> {
    return call('quick_log', { date, text, minutes, addTo });
  }
  sameWork(date: IsoDate, text: string): Promise<SameWork | null> {
    return call('same_work', { date, text });
  }
  items(numbers?: string[]): Promise<ItemSummary[]> {
    return call('items', { numbers: numbers ?? null });
  }
  itemSetDone(id: string, done: boolean, today: IsoDate): Promise<void> {
    return call('item_set_done', { id, done, today });
  }

  captureLines(text: string, today: IsoDate): Promise<CaptureLines> {
    return call('capture_lines_of', { text, today });
  }
  parseCapture(text: string, today: IsoDate): Promise<Capture> {
    return call('parse_capture_line', { text, today });
  }
  captureLog(text: string, today: IsoDate): Promise<Logged> {
    return call('capture_log', { text, today });
  }

  drafts(): Promise<Draft[]> {
    return call('drafts');
  }
  keepDraft(draft: Draft): Promise<void> {
    return call('keep_draft', { ...draft });
  }
  dropDraft(place: string): Promise<void> {
    return call('drop_draft', { place });
  }

  trayDay(date: IsoDate): Promise<TrayDay> {
    return call('tray_day', { date });
  }
  trayAdd(date: IsoDate, text: string): Promise<TrayDay> {
    return call('tray_add', { date, text });
  }
  traySetMinutes(id: string, minutes: number): Promise<TrayDay> {
    return call('tray_set_minutes', { id, minutes });
  }
  traySetNote(id: string, note: string, was: string | null): Promise<TrayDay> {
    return call('tray_set_note', { id, note, was });
  }
  noteToTicket(note: string, id: string): Promise<TrayDay> {
    return call('note_to_ticket', { note, id });
  }
  traySetDone(id: string, done: boolean): Promise<TrayDay> {
    return call('tray_set_done', { id, done });
  }
  traySetProject(id: string, projectId: string | null): Promise<TrayDay> {
    return call('tray_set_project', { id, projectId });
  }
  traySetRecurring(id: string, recurringId: string | null): Promise<TrayDay> {
    return call('tray_set_recurring', { id, recurringId });
  }
  trayCarry(id: string, date: IsoDate): Promise<TrayDay> {
    return call('tray_carry', { id, date });
  }
  trayItem(id: string): Promise<TrayItem | null> {
    return call('tray_item', { id });
  }
  meetingSeries(): Promise<MeetingSeries[]> {
    return call('meeting_series');
  }
  logMeeting(seriesId: string, today: IsoDate, minutes: number): Promise<Entry> {
    return call('log_meeting', { seriesId, today, minutes });
  }
  skipMeeting(seriesId: string, today: IsoDate, skip: boolean): Promise<void> {
    return call('skip_meeting', { seriesId, today, skip });
  }
  saveMeetingSeries(id: string | null, input: SeriesInput): Promise<MeetingSeries> {
    return call('save_meeting_series', { id, input });
  }
  setMeetingSeriesDeleted(id: string, deleted: boolean): Promise<void> {
    return call('set_meeting_series_deleted', { id, deleted });
  }
  meetingNote(seriesId: string, date: IsoDate): Promise<Note> {
    return call('meeting_note', { seriesId, date });
  }
  bell(today: IsoDate, now: number): Promise<BellItem[]> {
    return call('bell', { today, now });
  }
  pins(today: IsoDate): Promise<PinItem[]> {
    return call('pins', { today });
  }
  projectGlances(today: IsoDate): Promise<ProjectGlance[]> {
    return call('project_glances', { today });
  }
  pin(kind: CardKind, id: string, chaseOn: IsoDate | null): Promise<void> {
    return call('pin', { kind, id, chaseOn });
  }
  unpin(kind: CardKind, id: string): Promise<void> {
    return call('unpin', { kind, id });
  }

  trayRemove(id: string): Promise<TrayDay> {
    return call('tray_remove', { id });
  }
  trayRestore(id: string): Promise<TrayDay> {
    return call('tray_restore', { id });
  }

  ribbon(today: IsoDate): Promise<RibbonWeek[]> {
    return call('ribbon', { today });
  }
  weekSheet(date: IsoDate, today: IsoDate, groupBy: GroupBy | null): Promise<WeekSheet> {
    return call('week_sheet', { date, today, groupBy });
  }
  listTicks(weekStart: IsoDate): Promise<Tick[]> {
    return call('list_ticks', { weekStart });
  }
  setTick(weekStart: IsoDate, day: IsoDate, lineKey: string, done: boolean): Promise<void> {
    return call('set_tick', { weekStart, day, lineKey, done });
  }

  listTimesheetCodes(): Promise<TimesheetCode[]> {
    return call('list_timesheet_codes');
  }
  saveTimesheetCode(id: string | null, input: CodeInput): Promise<TimesheetCode> {
    return call('save_timesheet_code', { id, input });
  }
  categoryCodes(): Promise<CategoryCode[]> {
    return call('category_codes');
  }
  setCategoryCode(category: string, codeId: string | null): Promise<void> {
    return call('set_category_code', { category, codeId });
  }
  kindCodes(): Promise<KindCode[]> {
    return call('kind_codes');
  }
  setKindCode(kind: string, codeId: string | null): Promise<void> {
    return call('set_kind_code', { kind, codeId });
  }

  listCustomFields(): Promise<CustomField[]> {
    return call('list_custom_fields');
  }
  saveCustomField(id: string | null, input: FieldInput): Promise<CustomField> {
    return call('save_custom_field', { id, input });
  }
  deleteCustomField(id: string): Promise<void> {
    return call('delete_custom_field', { id });
  }
  listCustomValues(recordId: string): Promise<CustomValue[]> {
    return call('list_custom_values', { recordId });
  }
  setCustomValue(fieldId: string, recordId: string, value: string): Promise<string> {
    return call('set_custom_value', { fieldId, recordId, value });
  }


  canvas(today: IsoDate, width: number | null): Promise<DeskData> {
    return call('canvas', { today, width });
  }
  canvasMove(kind: CardKind, id: string, x: number, y: number): Promise<void> {
    return call('canvas_move', { kind, id, x, y });
  }
  canvasArea(projectId: string, x: number, y: number, w: number, h: number): Promise<void> {
    return call('canvas_area', { projectId, x, y, w, h });
  }
  canvasAreaRemove(projectId: string): Promise<void> {
    return call('canvas_area_remove', { projectId });
  }
  canvasAreaCollapse(projectId: string, collapsed: boolean): Promise<void> {
    return call('canvas_area_collapse', { projectId, collapsed });
  }
  canvasLabelSave(id: string | null, label: string, x: number, y: number, w: number, h: number, collapsed: boolean): Promise<string> {
    return call('canvas_label_save', { id, label, x, y, w, h, collapsed });
  }
  canvasLabelRemove(id: string, removed: boolean): Promise<void> {
    return call('canvas_label_remove', { id, removed });
  }
  canvasArchive(cards: CardRef[]): Promise<void> {
    return call('canvas_archive', { cards });
  }
  canvasUnarchive(card: CardRef, at: { x: number; y: number } | null): Promise<void> {
    return call('canvas_unarchive', { kind: card.kind, id: card.id, x: at?.x ?? null, y: at?.y ?? null });
  }
  canvasArchived(): Promise<CanvasCard[]> {
    return call('canvas_archived');
  }
  board(today: IsoDate, key: string): Promise<BoardData> {
    return call('board', { today, key });
  }
  canvasLink(a: CardRef, b: CardRef, drawn: boolean): Promise<void> {
    return call('canvas_link', { aKind: a.kind, aId: a.id, bKind: b.kind, bId: b.id, drawn });
  }
  canvasLinkReset(a: CardRef, b: CardRef): Promise<void> {
    return call('canvas_link_reset', { aKind: a.kind, aId: a.id, bKind: b.kind, bId: b.id });
  }

  listResponses(): Promise<SavedResponse[]> {
    return call('list_responses');
  }
  responsesFor(ticket: string | null, today: IsoDate, name: string | null): Promise<FilledResponse[]> {
    return call('responses_for', { ticket, today, name });
  }
  openTicketLink(ticket: string, url: string): Promise<void> {
    return call('open_ticket_link', { ticket, url });
  }
  saveResponses(items: ResponseInput[]): Promise<SavedResponse[]> {
    return call('save_responses', { items });
  }

  nextUp(): Promise<NextUpItem[]> {
    return call('next_up');
  }
  setNextUp(items: string[]): Promise<NextUpItem[]> {
    return call('set_next_up', { items });
  }
  bringUp(today: IsoDate, kind: ComeBackKind, id: string, title: string, on?: IsoDate): Promise<IsoDate> {
    return call('bring_up', { today, kind, id, title, on: on ?? null });
  }
  pastedTickets(text: string): Promise<string[] | null> {
    return call('pasted_tickets', { text });
  }
  findDay(text: string, today: IsoDate): Promise<IsoDate | null> {
    return call('find_day', { text, today });
  }
  standup(today: IsoDate): Promise<string> {
    return call('standup', { today });
  }
  bringUpDays(today: IsoDate): Promise<IsoDate[]> {
    return call('bring_up_days', { today });
  }
  followUps(): Promise<FollowUp[]> {
    return call('follow_ups');
  }
  ticketAges(today: IsoDate): Promise<OpenAge[]> {
    return call('ticket_ages', { today });
  }
  clearFollowUp(kind: ComeBackKind, id: string): Promise<void> {
    return call('clear_follow_up', { kind, id });
  }
  tickNextUp(id: string, done: boolean): Promise<void> {
    return call('tick_next_up', { id, done });
  }
  whereWasI(today: IsoDate, trigger: ResumeTrigger, awayMinutes: number): Promise<ResumeCard | null> {
    return call('where_was_i', { today, trigger, awayMinutes });
  }
  timerOffer(seconds: number, quiet: number[]): Promise<TimerOffer> {
    return call('timer_offer', { seconds, quiet });
  }

  phoneLaunch(): Promise<PhoneLaunch | null> {
    return call('phone_launch');
  }
  phoneAllowNotifications(): Promise<boolean> {
    return call('phone_allow_notifications');
  }
  planNudges(today: IsoDate, now: number): Promise<void> {
    return call('plan_nudges', { today, now });
  }
  lastSwap(): Promise<string | null> {
    return call('last_swap');
  }
  makeSyncFile(today: IsoDate): Promise<string | null> {
    return call('make_sync_file', { today });
  }
  pickSyncFile(): Promise<string | null> {
    return call('pick_sync_file');
  }
  checkSyncFile(secret?: string, kind?: SecretKind): Promise<SyncReport> {
    return call('check_sync_file', { secret: secret ?? null, kind: kind ?? null });
  }
  bringInSyncFile(secret?: string, kind?: SecretKind): Promise<SyncReport> {
    return call('bring_in_sync_file', { secret: secret ?? null, kind: kind ?? null });
  }
  fingerprintStatus(): Promise<FingerprintStatus> {
    return call('fingerprint_status');
  }
  fingerprintOn(password: string): Promise<void> {
    return call('fingerprint_on', { password });
  }
  fingerprintOff(): Promise<void> {
    return call('fingerprint_off');
  }
  fingerprintUnlock(): Promise<UnlockOutcome> {
    return call('fingerprint_unlock');
  }

  listNotes(query: string, kind: NoteKind | null, includeArchived: boolean): Promise<NoteList> {
    return call('list_notes', { query, kind, includeArchived });
  }
  getNote(id: string): Promise<Note> {
    return call('get_note', { id });
  }
  createNote(note: NoteInput): Promise<Note> {
    return call('create_note', { note });
  }
  dailyNoteStart(today: IsoDate): Promise<string> {
    return call('daily_note_start', { today });
  }
  dailyNote(date: IsoDate): Promise<Note | null> {
    return call('daily_note', { date });
  }
  saveDailyNote(date: IsoDate, body: string, was: string | null): Promise<Note | null> {
    return call('save_daily_note', { date, body, was });
  }
  updateNote(id: string, changes: NoteChanges, was: string | null = null): Promise<Note> {
    return call('update_note', { id, changes, was });
  }
  setNoteArchived(id: string, archived: boolean): Promise<void> {
    return call('set_note_archived', { id, archived });
  }
  setNoteKeep(id: string, keep: boolean): Promise<void> {
    return call('set_note_keep', { id, keep });
  }
  setNoteDeleted(id: string, deleted: boolean): Promise<void> {
    return call('set_note_deleted', { id, deleted });
  }
  setNoteTemplate(id: string, template: boolean): Promise<void> {
    return call('set_note_template', { id, template });
  }
  setNoteTicks(id: string, ticks: string[]): Promise<Note> {
    return call('set_note_ticks', { id, ticks });
  }
  noteFromTemplate(id: string, title: string, values: { name: string; value: string }[]): Promise<Note> {
    return call('note_from_template', { id, title, values });
  }
  mopBlanks(text: string): Promise<string[]> {
    return call('mop_blanks', { text });
  }
  mopChecklist(text: string, ticks: string[]): Promise<CheckLine[]> {
    return call('mop_checklist', { text, ticks });
  }
  importMops(files: MopFile[]): Promise<MopImport> {
    return call('import_mops', { files });
  }
  saveMopFile(id: string): Promise<string | null> {
    return call('save_mop_file', { id });
  }  mopTemplates(ticket: string): Promise<MopTemplate[]> {
    return call('mop_templates', { ticket });
  }
  attachMop(ticket: string, templateId: string | null, pageId: string | null, values: [string, string][], title: string, today: IsoDate): Promise<Note> {
    return call('attach_mop', { ticket, templateId, pageId, values, title, today });
  }
  attachMopFile(ticket: string, file: MopFile, today: IsoDate): Promise<MopImport> {
    return call('attach_mop_file', { ticket, file, today });
  }
  mopRuns(ticket: string | null): Promise<MopRun[]> {
    return call('mop_runs', { ticket });
  }
  mopRun(id: string): Promise<MopRun | null> {
    return call('mop_run', { id });
  }
  mopLink(id: string, ticket: string, today: IsoDate): Promise<boolean> {
    return call('mop_link', { id, ticket, today });
  }
  mopAddTickets(id: string, tickets: string, today: IsoDate): Promise<boolean> {
    return call('mop_add_tickets', { id, tickets, today });
  }
  mopDropTicket(id: string, ticket: string): Promise<void> {
    return call('mop_drop_ticket', { id, ticket });
  }
  ticketRenumber(from: string, to: string, remember: boolean): Promise<string> {
    return call('ticket_renumber', { from, to, remember });
  }
  ticketOldNumbers(): Promise<OldNumbers[]> {
    return call('ticket_old_numbers');
  }
  mopSetStatus(id: string, status: MopStatus): Promise<void> {
    return call('mop_set_status', { id, status });
  }
  mopSetWindow(id: string, on: IsoDate | null, at: number | null): Promise<void> {
    return call('mop_set_window', { id, on, at });
  }
  mopTick(id: string, ticks: string[]): Promise<Note> {
    return call('mop_tick', { id, ticks });
  }
  mopSetSeen(id: string, key: string, text: string): Promise<void> {
    return call('mop_set_seen', { id, key, text });
  }
  wiki(): Promise<WikiList> {
    return call('wiki');
  }
  wikiPage(id: string): Promise<WikiPage> {
    return call('wiki_page', { id });
  }
  wikiPageByTitle(title: string): Promise<string | null> {
    return call('wiki_page_by_title', { title });
  }
  wikiSpaceSave(id: string | null, name: string, color: string | null): Promise<string> {
    return call('wiki_space_save', { id, name, color });
  }
  wikiSpaceDelete(id: string): Promise<void> {
    return call('wiki_space_delete', { id });
  }
  wikiPlace(id: string, spaceId: string | null, parentId: string | null, position: number | null): Promise<void> {
    return call('wiki_place', { id, spaceId, parentId, position });
  }
  noteVersions(id: string): Promise<NoteVersion[]> {
    return call('note_versions', { id });
  }
  exportWikiSpace(spaceId: string | null, name: string): Promise<string | null> {
    return call('export_wiki_space', { spaceId, name });
  }


  search(query: string, today: IsoDate, commands: string[]): Promise<SearchResult> {
    return call('search', { query, today, commands });
  }

  recurring(today: IsoDate): Promise<Recurring[]> {
    return call('recurring_list', { today });
  }
  saveRecurring(id: string | null, input: RecurringInput): Promise<void> {
    return call('recurring_save', { id, input });
  }
  recurringDone(id: string, date: IsoDate): Promise<MarkedDone> {
    return call('recurring_done', { id, date });
  }
  recurringRenewed(id: string, expires: IsoDate, date: IsoDate): Promise<MarkedDone> {
    return call('recurring_renewed', { id, expires, date });
  }
  recurringHistory(id: string): Promise<PastTime[]> {
    return call('recurring_history', { id });
  }
  recurringUndo(marked: MarkedDone): Promise<void> {
    return call('recurring_undo', { marked });
  }
  setRecurringDeleted(id: string, deleted: boolean): Promise<void> {
    return call('recurring_set_deleted', { id, deleted });
  }
  recurringChoices(): Promise<{ frequencies: Frequency[]; kinds: string[] }> {
    return call('recurring_choices');
  }

  lists(): Promise<ShopList[]> {
    return call('lists');
  }
  createList(title: string, items: string): Promise<ShopList> {
    return call('list_create', { title, items });
  }
  renameList(id: string, title: string): Promise<ShopList> {
    return call('list_rename', { id, title });
  }
  setListDeleted(id: string, deleted: boolean): Promise<void> {
    return call('list_set_deleted', { id, deleted });
  }
  addListItems(id: string, text: string): Promise<ShopList> {
    return call('list_add_items', { id, text });
  }
  listItemDone(itemId: string, done: boolean): Promise<ShopList> {
    return call('list_item_done', { id: itemId, done });
  }
  listItemText(itemId: string, text: string): Promise<ShopList> {
    return call('list_item_text', { id: itemId, text });
  }
  listItemDeleted(itemId: string, deleted: boolean): Promise<ShopList> {
    return call('list_item_deleted', { id: itemId, deleted });
  }
  resetList(id: string): Promise<ShopList> {
    return call('list_reset', { id });
  }

  setUseMode(mode: UseMode): Promise<Prefs> {
    return call('set_use_mode', { mode });
  }
  whileAway(today: IsoDate, now: number): Promise<AwayList> {
    return call('while_away', { today, now });
  }
}
