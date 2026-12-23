// What of the Desk's side panel is open, kept while the app runs (leaving the Desk and coming
// back, or the bell asking for the open tickets, finds it as it was).

export const deskPanel = $state({
  /** The panel itself; folded away the cards get the whole width. */
  open: true,
  /** Every ticket still open from before, not only the first few. */
  allOpen: false,
  /** The ones waiting for their day, under them. */
  waiting: false,
  /** Jot, Today's note and Meetings. */
  notes: false,
});
