import type { Row } from './rows';

/** The rows an action applies to: the same kind as the row pointed at, in visible order. */
export interface Chosen {
  type: Row['type'];
  /** ID of an item, a draft, or an example. */
  ids: string[];
  /** The row pointed at. */
  row: Row;
}

const idOf = ({ example, node }: Row): string => example?.id ?? node.id;

/** A row outside the selection counts alone. Rows filtered out are not touched. */
export function chosenFrom(rows: Row[], selected: string[], row: Row): Chosen {
  const keys = new Set(selected.includes(row.key) ? selected : [row.key]);
  const same = rows.filter(
    (one) =>
      keys.has(one.key) &&
      one.type === row.type &&
      (row.type !== 'example' || one.node.id === row.node.id),
  );
  return { type: row.type, ids: same.map(idOf), row };
}
