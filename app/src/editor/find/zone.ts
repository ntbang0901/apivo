import { StateEffect, StateField } from '@codemirror/state';
import { Decoration, type DecorationSet, type EditorView, ViewPlugin } from '@codemirror/view';

export interface Zone {
  from: number;
  to: number;
}

/** The "only in selection" zone; it follows the text as content changes. */
export const setZone = StateEffect.define<Zone | null>({
  map: (zone, change) =>
    zone && { from: change.mapPos(zone.from, -1), to: change.mapPos(zone.to, 1) },
});

export const zone = StateField.define<Zone | null>({
  create: () => null,
  update(value, transaction) {
    for (const effect of transaction.effects) if (effect.is(setZone)) return effect.value;
    if (!value || !transaction.docChanged) return value;
    const { changes } = transaction;
    return { from: changes.mapPos(value.from, -1), to: changes.mapPos(value.to, 1) };
  },
});

const line = Decoration.line({ class: 'cm-findZone' });

function draw(view: EditorView): DecorationSet {
  const value = view.state.field(zone);
  const lines = [];
  if (value) {
    for (const { from, to } of view.visibleRanges) {
      // A selection stopping at the very start of a line includes no text of that line.
      for (let at = Math.max(from, value.from); at <= to && at < value.to; ) {
        const row = view.state.doc.lineAt(at);
        lines.push(line.range(row.from));
        at = row.to + 1;
      }
    }
  }
  return Decoration.set(lines, true);
}

export const zoneMark = ViewPlugin.define(
  (view) => ({
    list: draw(view),
    update(update) {
      const moved = update.state.field(zone) !== update.startState.field(zone);
      if (moved || update.docChanged || update.viewportChanged) this.list = draw(update.view);
    },
  }),
  { decorations: (plugin) => plugin.list },
);
