// Uses the real desktop app the way a person does: real key presses in the real window, then
// checks what the screen shows and what was saved. The other tests never open a screen, which
// is how the top box could lose everything typed into it from 0.6.0 to 0.8.3 (round 21).
//
// Linux only. It needs WebKitWebDriver: the package webkitgtk-webdriver, or webkit2gtk-driver on
// Ubuntu 24.04 and older. No npm packages.
//   cd web && npm run build && cd ..
//   cargo build -p shiftbook-desktop --features tauri/custom-protocol
//   xvfb-run -a node apps/desktop/smoke/smoke.mjs target/debug/shiftbook-desktop
// It always starts on an empty, throwaway data folder. When a step fails it leaves a picture of
// the window in apps/desktop/smoke/failures/ (gitignored).
import { spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const binary = resolve(process.argv[2] ?? 'target/debug/shiftbook-desktop');
const PORT = 4450;
const PASSWORD = 'made up smoke words 42';
const KEY = { ctrl: '\uE009', enter: '\uE007', esc: '\uE00C' };

const home = mkdtempSync(join(tmpdir(), 'shiftbook-smoke-'));
const driver = spawn('WebKitWebDriver', [`--port=${PORT}`], {
  stdio: 'ignore',
  env: {
    ...process.env,
    XDG_DATA_HOME: join(home, 'data'),
    XDG_CONFIG_HOME: join(home, 'config'),
    TAURI_WEBVIEW_AUTOMATION: 'true',
    WEBKIT_DISABLE_COMPOSITING_MODE: '1',
  },
});
let driverError = null;
driver.on('error', (e) => (driverError = e));

const sleep = (ms) => new Promise((done) => setTimeout(done, ms));
let session = '';

async function send(method, path, body) {
  const res = await fetch(`http://127.0.0.1:${PORT}${path}`, {
    method,
    headers: { 'Content-Type': 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const { value } = await res.json();
  if (!res.ok) throw new Error(`${value.error}: ${value.message}`);
  return value;
}
const inPage = (script, ...args) => send('POST', `/session/${session}/execute/sync`, { script, args });
const actions = (list) =>
  send('POST', `/session/${session}/actions`, { actions: [{ type: 'key', id: 'keys', actions: list }] });

const down = (value) => ({ type: 'keyDown', value });
const up = (value) => ({ type: 'keyUp', value });
const type = (text) => actions([...text].flatMap((c) => [down(c), up(c)]));
const press = (...keys) => actions([...keys.map(down), ...[...keys].reverse().map(up)]);

/** Wait until `check` gives something true, and return it. */
async function until(what, check, ms = 30_000) {
  const end = Date.now() + ms;
  for (;;) {
    const got = await check();
    if (got) return got;
    if (Date.now() > end) throw new Error(`Gave up waiting for: ${what}`);
    await sleep(150);
  }
}
const shows = (text) =>
  until(`"${text}" on the screen`, () => inPage('return document.body.innerText.includes(arguments[0])', text));
const focus = (selector) =>
  until(`the box ${selector}`, () =>
    inPage(
      'const e = document.querySelector(arguments[0]); if (!e || e.disabled) return false; e.focus(); return document.activeElement === e',
      selector,
    ),
  );
const pressButton = (label) =>
  until(`the button "${label}"`, () =>
    inPage(
      `const b = [...document.querySelectorAll('button')].find((b) => b.offsetParent && !b.disabled && b.innerText.trim() === arguments[0]);
       if (!b) return false; b.click(); return true`,
      label,
    ),
  );
const typed = () => inPage('return document.activeElement.value');
/** The box with the cursor in it holds exactly this. */
async function holds(text) {
  const got = await typed();
  if (got !== text) throw new Error(`Typed "${text}" but the box holds "${got}"`);
}
// The top box is always on the page; it only takes the Tab key while it is open.
const TOP_BOX = 'input[aria-label="Log, note or find"]';
async function openTopBox() {
  await press(KEY.ctrl, ' ');
  await until('the top box', () => inPage(`return document.activeElement === document.querySelector('${TOP_BOX}')`));
}
const topBoxCloses = () =>
  until('the top box to close', () => inPage(`return document.querySelector('${TOP_BOX}').tabIndex === -1`));

/** Find logged work in the top box and open it: its details slide in. */
async function openWork(name) {
  await openTopBox();
  await type(name);
  await until(`${name} in the results`, () =>
    inPage(`return !!document.querySelector('[role=option][aria-selected=true]')?.innerText.includes(arguments[0])`, name),
  );
  await press(KEY.enter);
  await until('its notepad', () => inPage(`return !!document.querySelector('.drawer.on #dr-notes')`));
}
/** The box shows exactly this. */
const boxHolds = (selector, text) =>
  until(`${selector} to hold "${text}"`, () => inPage('return document.querySelector(arguments[0])?.value === arguments[1]', selector, text), 8000);
/** What is stored as the notepad of the logged work with this title. */
const stored = (title) =>
  send('POST', `/session/${session}/execute/async`, {
    script: `const [title, done] = arguments; const { invoke } = window.__TAURI_INTERNALS__;
      const day = new Date(Date.now() - new Date().getTimezoneOffset() * 60000).toISOString().slice(0, 10);
      invoke('list_entries', { from: day, to: day }).then((l) => done(l.find((e) => e.description === title) ?? null), (e) => done(String(e)))`,
    args: [title],
  });
/** Another screen (or device) writes in that notepad meanwhile. */
const writeElsewhere = async (title, text) => {
  const e = await stored(title);
  await send('POST', `/session/${session}/execute/async`, {
    script: `const [id, text, was, done] = arguments;
      window.__TAURI_INTERNALS__.invoke('set_entry_notes', { id, notes: text, was }).then(() => done(true), (x) => done(String(x)))`,
    args: [e.id, text, e.notes ?? ''],
  });
};
/** The names of a ticket's MOPs, in order. */
const mopsOn = (ticket) =>
  send('POST', `/session/${session}/execute/async`, {
    script: `const [ticket, done] = arguments;
      window.__TAURI_INTERNALS__.invoke('mop_runs', { ticket }).then((l) => done(l.map((r) => r.title).sort()), (e) => done([String(e)]))`,
    args: [ticket],
  });
const pressMenu = (label) =>
  until(`"${label}" in the menu`, () =>
    inPage(
      `const b = [...document.querySelectorAll('[role^=menuitem]')].find((b) => b.innerText.includes(arguments[0])); if (!b) return false; b.click(); return true`,
      label,
    ),
  );
async function unlock() {
  await shows('Shiftbook is locked');
  await focus('#unlock-secret');
  await type(PASSWORD);
  await press(KEY.enter);
  await shows('Desk');
}
const LOG_BOX = 'input[placeholder*="patched print server"]';

const steps = [
  ['Set a password', async () => {
    await shows('Welcome to Shiftbook');
    await focus('#new-password');
    await type(PASSWORD);
    await focus('#confirm-password');
    await type(PASSWORD);
    await pressButton('Create password');
  }],
  ['Save the recovery key', async () => {
    await shows('Your recovery key');
    const groups = await inPage("return [...document.querySelectorAll('ol.key code')].map((e) => e.innerText)");
    await inPage("document.querySelector('label.check input').click()");
    for (const box of ['#check-0', '#check-1']) {
      await focus(box);
      const label = await inPage("return document.activeElement.labels[0].innerText");
      await type(groups[Number(label.match(/\d+/)[0]) - 1]);
    }
    await pressButton('Continue');
  }],
  ['Finish the first-run screens', async () => {
    await shows("What's Shiftbook for?");
    await pressButton('Carry on');
    await shows('A few helpers');
    await pressButton('Skip');
    await shows('Your Desk is clear.');
  }],
  ['Log work from the top box', async () => {
    await openTopBox();
    await type('fix printer INC0045678 45m');
    await sleep(400); // the app reads the line as it is typed
    await holds('fix printer INC0045678 45m');
    await press(KEY.enter);
    await topBoxCloses();
    await shows('fix printer');
    await shows('45m today');
  }],
  ['Log work from the Log work box', async () => {
    await focus('input[placeholder*="patched print server"]');
    await type('patched print server 30m');
    await holds('patched print server 30m');
    await press(KEY.enter);
    await shows('patched print server');
    await shows('1h 15m today');
  }],
  ['Find it again', async () => {
    await openTopBox();
    await type('printer');
    await sleep(400);
    await holds('printer');
    await until('fix printer in the results', () =>
      inPage("return [...document.querySelectorAll('[role=option]')].some((e) => e.innerText.includes('fix printer'))"),
    );
    await press(KEY.esc);
    await topBoxCloses();
  }],
  ['Write a jot on the Desk', async () => {
    await pressButton('Notes');
    await pressButton('New note');
    await focus('textarea');
    await type('Call about the spare cable');
    await holds('Call about the spare cable');
    await pressButton('Desk');
    await shows('Call about the spare cable');
  }],
  ['Lock, unlock, and it is all still there', async () => {
    await press(KEY.ctrl, 'l');
    await shows('Shiftbook is locked');
    await focus('#unlock-secret');
    await type(PASSWORD);
    await press(KEY.enter);
    await shows('fix printer');
    await shows('patched print server');
    await shows('Call about the spare cable');
    await shows('1h 15m today');
  }],
  // Files dropped while Attach a MOP is open are for that ticket. A script can't drag from the
  // desktop, so this makes the same events the window gets.
  ['Drop files into Attach a MOP', async () => {
    const drop = (...files) =>
      inPage(
        `const d = new DataTransfer(); for (const [name, text] of arguments[0]) d.items.add(new File([text], name));
         for (const t of ['dragover', 'drop']) document.querySelector('.dlg').dispatchEvent(new DragEvent(t, { dataTransfer: d, bubbles: true, cancelable: true }))`,
        files,
      );
    // The ticket line on the card opens the box of its tickets.
    await until("the card's ticket", () =>
      inPage(`const b = [...document.querySelectorAll('button')].find((b) => b.innerText.includes('INC0045678')); b?.click(); return !!b`),
    );
    await pressButton('+ MOP');
    await shows('Attach a MOP to INC0045678');
    await drop(['steps.docx', 'PK\u0003\u0004']);
    await shows("Word files can't be read yet");
    await drop(['Printer swap.txt', '1. Unplug it\r\n2. Swap it'], ['Printer test.txt', '1. Print a page']);
    await until('both MOPs on the ticket', async () => (await mopsOn('INC0045678')).join() === 'Printer swap,Printer test');
    await until('its chip to say 2 MOPs', () =>
      inPage(`const b = document.querySelector('button[title^="2 MOPs for INC0045678"]'); b?.click(); return !!b`),
    );
    await pressMenu('Printer swap');
    await shows('Unplug it');
  }],
  ['Put one MOP on another ticket too', async () => {
    await pressButton('+ Another ticket');
    await focus('input[aria-label="Other tickets for this MOP"]');
    await type('INC0045679');
    await press(KEY.enter);
    await until('the MOP on the other ticket', async () => (await mopsOn('INC0045679')).join() === 'Printer swap');
    await until('its × there', () => inPage(`return !!document.querySelector('[aria-label="Take this MOP off INC0045679"]')`));
    await inPage(`document.querySelector('[aria-label="Printer swap window"] [aria-label="Close"]').click()`);
  }],
  // Round 28: every screen keeps what is being typed. No waiting before the lock here: the
  // words are on their way when it comes.
  ['Half-written words survive a lock', async () => {
    await focus(LOG_BOX);
    await type('half a log line');
    await inPage(`document.querySelector('button.folded').click()`);
    await focus('textarea[aria-label="Jot"]');
    await type('half a jot');
    await openWork('fix printer');
    await focus('#dr-notes');
    await type('left at the front desk');
    await press(KEY.ctrl, 'l');
    await unlock();
    await boxHolds(LOG_BOX, 'half a log line');
    await boxHolds('textarea[aria-label="Jot"]', 'half a jot');
    const { notes } = await stored('fix printer');
    if (notes !== 'left at the front desk') throw new Error(`The notepad was stored as "${notes}"`);
  }],
  ['Newer words are never written over', async () => {
    await openWork('fix printer');
    await boxHolds('#dr-notes', 'left at the front desk');
    await writeElsewhere('fix printer', 'left at the front desk, bay 2');
    await focus('#dr-notes');
    await type(' by me');
    await shows('Changed somewhere else since you opened this.');
    await pressButton('Keep both');
    await shows('Saved');
    const { notes } = await stored('fix printer');
    if (!notes.startsWith('left at the front desk, bay 2\n\n') || !notes.includes('by me'))
      throw new Error(`The notepad was stored as "${notes}"`);
  }],
  ['Undo puts back only what it changed', async () => {
    await pressButton('Done');
    await focus('[data-entry-row]');
    await press('\uE032'); // F2 renames
    await until('the name box', () => inPage(`return document.activeElement.value === 'fix printer'`));
    await press(KEY.ctrl, 'a');
    await type('mend printer');
    await press(KEY.enter);
    await shows('mend printer');
    await openWork('mend printer');
    await focus('#dr-notes');
    await type('written after the new name ');
    await shows('Saved');
    await pressButton('Undo');
    await until('the old name', async () => typeof (await stored('fix printer')) === 'object' && (await stored('fix printer')));
    const { notes } = await stored('fix printer');
    if (!notes.includes('written after the new name')) throw new Error(`The notepad was stored as "${notes}"`);
    await boxHolds('#dr-title', 'fix printer');
  }],
  ['Words that are too long are kept, not dropped', async () => {
    await inPage(`const e = document.querySelector('#dr-notes'); e.value = 'long paste '.repeat(2000);
      e.dispatchEvent(new Event('input', { bubbles: true }))`);
    await shows('Not saved.');
    await press(KEY.ctrl, 'l');
    await unlock();
    await shows("isn't saved yet");
    await pressButton('Open it');
    await until('the long words to be back', () =>
      inPage(`return document.querySelector('textarea[aria-label="fix printer notepad"]')?.value.startsWith('long paste long paste')`),
    );
    await shows('Not saved.');
  }],
];

let failed = false;
let step = 'Start the app';
try {
  await until('WebKitWebDriver', async () => {
    if (driverError) throw new Error(`WebKitWebDriver did not start: ${driverError.message}`);
    return send('GET', '/status').then(() => true, () => false);
  });
  ({ sessionId: session } = await send('POST', '/session', {
    capabilities: { alwaysMatch: { 'webkitgtk:browserOptions': { binary, args: [] } } },
  }));
  for (const [name, run] of steps) {
    step = name;
    const from = Date.now();
    await run();
    console.log(`ok    ${name} (${((Date.now() - from) / 1000).toFixed(1)} s)`);
  }
} catch (e) {
  failed = true;
  console.error(`FAIL  ${step}: ${e.message}`);
  if (session) {
    const dir = join(dirname(fileURLToPath(import.meta.url)), 'failures');
    mkdirSync(dir, { recursive: true });
    const file = join(dir, `${step.toLowerCase().replace(/[^a-z0-9]+/g, '-')}.png`);
    const shot = await send('GET', `/session/${session}/screenshot`).catch(() => null);
    if (shot) {
      writeFileSync(file, Buffer.from(shot, 'base64'));
      console.error(`      Picture: ${file}`);
    }
  }
} finally {
  if (session) await send('DELETE', `/session/${session}`).catch(() => {});
  driver.kill();
  try {
    rmSync(home, { recursive: true, force: true });
  } catch {
    // Something of the system's may still be mounted in there; it is only a temporary folder.
  }
}
process.exit(failed ? 1 : 0);
