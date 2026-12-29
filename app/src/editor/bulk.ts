import type { Field } from '@/engine/api';

/** Writes a table as text and reads it back. The round trip loses nothing except spaces at both ends. */
export interface TextFormat<R> {
  write(rows: R[]): string;
  /** `old` is the table before editing, to keep what the text does not show, such as descriptions. */
  read(text: string, old: R[]): R[];
}

interface Named {
  name: string;
  enabled: boolean;
}

/** One `name: value` pair per line, disabled rows start with `//`. */
export function asLines<R extends Named>(
  valueIn: (row: R) => string | null,
  build: (value: string | null, known: R | undefined) => Omit<R, keyof Named>,
): TextFormat<R> {
  return {
    write: (rows) =>
      rows
        .filter((row) => row.name || valueIn(row))
        .map((row) => {
          const value = valueIn(row);
          const line = value === null ? row.name : `${row.name}: ${escapeLine(value)}`;
          return row.enabled ? line : `// ${line}`;
        })
        .join('\n'),
    read(text, old) {
      const left = [...old];
      return text
        .split('\n')
        .filter((line) => line.trim())
        .map((line) => {
          const off = /^\s*\/\/\s?/.exec(line);
          const { name, value } = splitLine(off ? line.slice(off[0].length) : line);
          const at = left.findIndex((row) => row.name === name);
          const [known] = at < 0 ? [] : left.splice(at, 1);
          return { ...build(value, known), name, enabled: !off } as R;
        });
    },
  };
}

export const fieldsAsText = asLines<Field>(
  ({ value }) => value,
  (value, known) => ({ value, description: known?.description ?? '' }),
);

function splitLine(line: string): { name: string; value: string | null } {
  // Names like `:authority` start with a colon.
  const at = line.indexOf(':', 1);
  if (at < 0) return { name: line.trim(), value: null };
  return { name: line.slice(0, at).trim(), value: unescapeLine(line.slice(at + 1).trim()) };
}

/** `\` is only doubled where it would be misread, so paths and regular expressions stay readable. */
const escapeLine = (text: string) => text.replace(/\\(?=[\\n\n])/g, '\\\\').replace(/\n/g, '\\n');
const unescapeLine = (text: string) =>
  text.replace(/\\([\\n])/g, (_, char: string) => (char === 'n' ? '\n' : char));

/**
 * Whether text pasted into a name cell is a whole table: several `name: value` lines, or two columns copied
 * from a spreadsheet.
 */
export function rowsFromPaste(text: string): Field[] | null {
  // A whole JSON or XML block is content, not a table.
  if (/^\s*[{[<]/.test(text)) return null;
  const query = rowsFromQuery(text.trim());
  if (query) return query;
  const lines = text.split(/\r?\n/).filter((line) => line.trim());
  const tabbed = lines.every((line) => line.includes('\t'));
  if (lines.length < 2 && !tabbed) return null;
  if (tabbed && lines.length) {
    return lines.map((line) => {
      const [name = '', value = '', description = ''] = line.split('\t').map((cell) => cell.trim());
      return { name, value, description, enabled: true };
    });
  }
  return lines.every((line) => line.includes(':')) ? fieldsAsText.read(lines.join('\n'), []) : null;
}

interface PasteInto {
  /** Replaces the current cell with these rows. */
  insert: (rows: Field[]) => void;
  /** Puts the text into the name cell verbatim. */
  keep: (text: string) => void;
}

/**
 * Pasting into an empty name cell. Returns `false` when it is ordinary text, so the cell takes it as usual.
 */
export function pasteIntoName(text: string, { insert, keep }: PasteInto): boolean {
  const pasted = rowsFromPaste(text);
  if (pasted) insert(pasted);
  // A one-line input drops line breaks when pasting; keep the text verbatim so it can still be moved to raw.
  else if (text.includes('\n')) keep(text);
  else return false;
  return true;
}

const QUERY = /^[^=&\s?]+=[^&\s]*(&[^=&\s]+(=[^&\s]*)?)+$/;

/** `a=1&b=2`, sometimes with the address before the `?` as well. */
function rowsFromQuery(text: string): Field[] | null {
  const query = text.replace(/^[^?\s]*\?/, '');
  if (!QUERY.test(query)) return null;
  return query.split('&').map((pair) => {
    const [name = '', ...rest] = pair.split('=');
    return { name, value: rest.join('='), description: '', enabled: true };
  });
}
