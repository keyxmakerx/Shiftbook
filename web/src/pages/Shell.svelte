<script lang="ts">
  // The unlocked app: the ribbon, one working view (a tab, a page from the Organise menu, or Settings) that
  // slides in from the direction you move, the windows floating over it and the bottom bar
  // with the bell, and the overlays (capture, drawer, paper menu, toast). Also the keyboard
  // shortcuts and the copy guard.
  import { onMount, untrack } from 'svelte';
  import { boards } from '../lib/boards.svelte';
  import { nextTextSize, shortcutFor, VIEWS, type View } from '../lib/keys';
  import { closeMenu, menuOpen } from '../lib/menu.svelte';
  import { scale } from '../lib/motion';
  import { app, focusLog, savePref, setView, shownTabs, shownViews } from '../lib/store.svelte';
  import { followDay, startShell } from '../lib/shellLife.svelte';
  import { redoLast, toast, undoLatest } from '../lib/toast.svelte';
  import BellPanel from '../components/BellPanel.svelte';
  import BoardScreen from '../components/BoardScreen.svelte';
  import BottomBar from '../components/BottomBar.svelte';
  import Capture from '../components/Capture.svelte';
  import WindowLayer from '../components/WindowLayer.svelte';
  import Drawer from '../components/Drawer.svelte';
  import PaperMenu from '../components/PaperMenu.svelte';
  import OtherDayBar from '../components/OtherDayBar.svelte';
  import Ribbon from '../components/Ribbon.svelte';
  import TimerBar from '../components/TimerBar.svelte';
  import ShortcutOverlay from '../components/ShortcutOverlay.svelte';
  import Toast from '../components/Toast.svelte';
  import AskText from '../components/AskText.svelte';
  import FindBar from '../components/FindBar.svelte';
  import { closeFind, finder, openFind, stampTime } from '../lib/finder.svelte';
  import DayPrompt from '../components/DayPrompt.svelte';
  import SplitPrompt from '../components/SplitPrompt.svelte';
  import TimeOffPrompt from '../components/TimeOffPrompt.svelte';
  import RecentSwitch from '../components/RecentSwitch.svelte';
  import LeavePrompt from '../components/LeavePrompt.svelte';
  import { lockOrOffer, watchLeave } from '../lib/leave.svelte';
  import { watchRecent } from '../lib/recent.svelte';
  import RenumberPrompt from '../components/RenumberPrompt.svelte';
  import Settings from '../views/Settings.svelte';
  import Canvas from '../views/Canvas.svelte';
  import Day from '../views/Day.svelte';
  import Timesheet from '../views/Timesheet.svelte';
  import Notes from '../views/Notes.svelte';
  import Items from '../views/Items.svelte';
  import Repeating from '../views/Repeating.svelte';
  import Lists from '../views/Lists.svelte';
  import Projects from '../views/Projects.svelte';
  import Wiki from '../views/Wiki.svelte';

  let { onLock }: { onLock: () => void } = $props();
  let problem = $state('');

  onMount(() => startShell((message) => (problem = message)));
  followDay();
  watchRecent();
  watchLeave();

  // Locking by hand offers the wrap-up first when it's late and not done (round 21). The
  // idle and sleep locks never ask.
  const lockByHand = () => void lockOrOffer(onLock);

  // At home the Timesheet is hidden: leave it if the mode changes while it's open.
  $effect(() => {
    if (app.ready && !shownViews().includes(app.view)) untrack(() => setView('desk'));
  });

  function order(v: View): number {
    return VIEWS.indexOf(v);
  }

  /** The views slide in the direction you move (Desk → Day → … → Settings). */
  function slide(_node: Element, { out }: { out: boolean }) {
    const k = scale();
    const dir = order(app.view) > order(app.previousView) ? 1 : -1;
    const sign = out ? -dir : dir;
    return {
      duration: (out ? 280 : 420) * k,
      easing: out ? (t: number) => t * t : (t: number) => 1 - Math.pow(1 - t, 3),
      css: (t: number) =>
        `transform: translateX(${(1 - t) * sign * 60}px) scale(${0.98 + 0.02 * t}); opacity: ${t}`,
    };
  }

  function onKeydown(event: KeyboardEvent) {
    const target = event.target as HTMLElement | null;
    const typing = !!target?.closest?.('input, textarea, select, [contenteditable="true"]');
    const s = shortcutFor({
      key: event.key,
      code: event.code,
      ctrlKey: event.ctrlKey,
      metaKey: event.metaKey,
      altKey: event.altKey,
      shiftKey: event.shiftKey,
      typing,
    }, shownTabs());
    if (!s) return;
    switch (s.kind) {
      case 'capture':
        event.preventDefault();
        closeMenu(true);
        app.captureOpen = !app.captureOpen;
        break;
      case 'lock':
        event.preventDefault();
        lockByHand();
        break;
      case 'undo':
        event.preventDefault();
        if (!undoLatest()) toast('Nothing to undo.');
        break;
      case 'redo':
        event.preventDefault();
        if (!redoLast()) toast('Nothing to redo.');
        break;
      case 'escape':
        if (app.organiseOpen) app.organiseOpen = false;
        else if (menuOpen()) closeMenu();
        else if (finder.open) closeFind();
        else if (app.captureOpen) app.captureOpen = false;
        else if (app.drawer) app.drawer = null;
        break;
      case 'just-today':
        if (app.view !== 'desk' || menuOpen() || app.captureOpen || app.drawer) return;
        event.preventDefault();
        app.justToday = !app.justToday;
        break;
      case 'focus-log':
        if (menuOpen() || app.captureOpen || app.drawer) return;
        event.preventDefault();
        focusLog();
        break;
      case 'view':
        if (menuOpen() || app.captureOpen) return;
        event.preventDefault();
        app.organiseOpen = false;
        setView(s.view);
        break;
      case 'organise':
        if (menuOpen() || app.captureOpen) return;
        event.preventDefault();
        app.organiseOpen = !app.organiseOpen;
        break;
      case 'zoom': {
        event.preventDefault();
        const size = nextTextSize(app.prefs?.textSize ?? 100, s.step);
        if (size !== app.prefs?.textSize) {
          void savePref('ui.text_size', String(size)).then((p) => p && toast(`Text size ${size}%`));
        }
        break;
      }
      case 'find-in':
        // Ctrl+F is ours either way, so the WebView's own find bar never opens over the app.
        event.preventDefault();
        if (menuOpen() || app.captureOpen) return;
        if (!openFind()) toast('Click in a notepad or open a MOP first, then press Ctrl+F.');
        break;
      case 'stamp':
        if (!(target instanceof HTMLTextAreaElement) || target.readOnly) return;
        event.preventDefault();
        stampTime(target);
        break;
      case 'menu-key':
        // Elements with a paper menu handle the Menu key themselves.
        break;
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<div class="app">
  <Ribbon onLock={lockByHand} onCapture={() => (app.captureOpen = true)} />
  <TimerBar />
  <OtherDayBar />
  <main class="stage">
    {#if problem}
      <p class="error pad" role="alert">{problem}</p>
    {:else if app.ready}
      {#key app.view}
        <section class="view" in:slide={{ out: false }} out:slide={{ out: true }} aria-label={app.view}>
          {#if app.view === 'desk'}
            <Canvas />
          {:else if app.view === 'day'}
            <Day />
          {:else if app.view === 'timesheet'}
            <Timesheet />
          {:else if app.view === 'notes'}
            <Notes />
          {:else if app.view === 'repeating'}
            <Repeating />
          {:else if app.view === 'items'}
            <Items />
          {:else if app.view === 'lists'}
            <Lists />
          {:else if app.view === 'projects'}
            <Projects />
          {:else if app.view === 'wiki'}
            <Wiki />
          {:else}
            <Settings />
          {/if}
        </section>
      {/key}
    {:else}
      <p class="pad lead">Opening your work log…</p>
    {/if}
    {#if app.ready}
      {#if boards.key}<BoardScreen />{/if}
      <WindowLayer />
      <BellPanel />
    {/if}
  </main>
  {#if app.ready}<BottomBar />{/if}
</div>

<Capture onLock={lockByHand} />
<Drawer />
<PaperMenu />
<Toast />
<DayPrompt />
<SplitPrompt />
<TimeOffPrompt />
<RecentSwitch />
<LeavePrompt />
<AskText />
<FindBar />
<RenumberPrompt />
<ShortcutOverlay />

<style>
  .app {
    height: 100vh;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }

  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .view {
    position: absolute;
    inset: 0;
    overflow: auto;
    padding: 14px 12px 24px;
  }

  .pad {
    padding: 20px;
  }

  .lead {
    color: var(--mut);
  }
</style>
