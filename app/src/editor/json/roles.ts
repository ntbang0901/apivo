import { tokens } from './tokens';

export type Role = 'all' | 'keys' | 'values';

export interface Part {
  from: number;
  to: number;
  role: Exclude<Role, 'all'>;
}

/** Where each field name and each value is in the JSON text. */
export function roleParts(text: string): Part[] {
  const list = tokens(text).filter(({ kind }) => kind !== 'note');
  return list.flatMap(({ kind, from, to }, index) =>
    /^[{}[\]:,]$/.test(kind)
      ? []
      : [{ from, to, role: list[index + 1]?.kind === ':' ? 'keys' : 'values' } as Part],
  );
}

/** A stretch lying wholly inside one field name or one value; spanning both belongs to neither. */
export function roleIn(parts: Part[], from: number, to: number): Exclude<Role, 'all'> | null {
  let low = 0;
  let high = parts.length - 1;
  while (low <= high) {
    const middle = (low + high) >> 1;
    const part = parts[middle] as Part;
    if (part.to <= from) low = middle + 1;
    else if (part.from > from) high = middle - 1;
    else return to <= part.to ? part.role : null;
  }
  return null;
}
