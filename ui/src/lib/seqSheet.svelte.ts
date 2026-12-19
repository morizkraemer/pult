// Sequence sheet <-> its title bar. When the window is too small for the
// Cue settings row, the sheet says so here and the title bar shows a
// "Cue settings" button; pressing it asks that sheet to open its cue pop-up.
class SeqSheetUi {
  /** Window ids whose sheet has no room for the Cue settings row. */
  noRow = $state<Record<string, boolean>>({});
  /** Window id whose sheet should open its cue pop-up on the Cue settings tab. */
  open = $state<string | null>(null);
}
export const seqSheet = new SeqSheetUi();
