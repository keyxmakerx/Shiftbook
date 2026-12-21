import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Logged } from './api';

const calls: unknown[][] = [];
vi.mock('./api', () => ({
  api: new Proxy({}, { get: (_t, name: string) => async (...args: unknown[]) => void calls.push([name, ...args]) }),
}));

const { loggedRow, loggedWords, redoLogged, undoLogged } = await import('./logged');

const entry = { id: 'e1', description: 'Switch upgrade', tickets: [{ number: 'CHG0012345' }] };
const did = (over: Partial<Logged>): Logged => ({ entry, made: false, lines: [], ...over }) as unknown as Logged;
const line = (id: string, ticket: string, before: number | null, minutes: number) => ({ id, ticket, before, minutes });

describe('what was logged', () => {
  beforeEach(() => void (calls.length = 0));

  it('says where the time went', () => {
    expect(loggedWords(did({ made: true }), 30)).toBe('Logged 30m on CHG0012345');
    expect(loggedWords(did({}), 30)).toBe('Added 30m to Switch upgrade');
    expect(loggedWords(did({ made: true }), 0)).toBe('Done: Switch upgrade');
    expect(loggedWords(did({ lines: [line('t1', 'INC1', 30, 45)] }), 15)).toBe('Added 15m to INC1: 45m in all');
    expect(loggedWords(did({ lines: [line('t1', 'INC1', null, 15), line('t2', 'INC2', 5, 20)] }), 30)).toBe('Logged 30m on INC1, INC2');
    expect(loggedRow(did({ lines: [line('t1', 'INC1', null, 15)] }))).toBe('t1');
    expect(loggedRow(did({}))).toBe('e1');
  });

  it('undoes and redoes only that', async () => {
    await undoLogged(did({ made: true }), 30);
    // Time added to an entry that was already there comes off; the entry stays.
    await undoLogged(did({}), 30);
    expect(calls).toEqual([['deleteEntry', 'e1'], ['addEntryMinutes', 'e1', -30]]);
    calls.length = 0;
    const lines = did({ lines: [line('t1', 'INC1', null, 15), line('t2', 'INC2', 5, 20)] });
    await undoLogged(lines, 30);
    await redoLogged(lines, 30);
    expect(calls).toEqual([['trayRemove', 't1'], ['traySetMinutes', 't2', 5], ['trayRestore', 't1'], ['traySetMinutes', 't2', 20]]);
  });
});
