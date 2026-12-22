// Naming a card: its key on the Desk, how the app's data calls refer to it, and its words.
import type { CanvasCard as Card, CardKind, CardRef } from '../api';

export const keyOf = (c: { kind: CardKind; id: string }) => `${c.kind}:${c.id}`;

export const refOf = (c: Card): CardRef => ({ kind: c.kind, id: c.id });

export function titleOf(c: Card): string {
  return c.entry?.description || c.tray?.item.ticket || c.note?.title || c.inbox?.text || 'this card';
}
