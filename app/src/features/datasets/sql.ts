import type { Completion, CompletionSource } from '@codemirror/autocomplete';

const KEYWORDS = [
  'SELECT',
  'FROM',
  'WHERE',
  'GROUP BY',
  'HAVING',
  'ORDER BY',
  'LIMIT',
  'OFFSET',
  'JOIN',
  'LEFT JOIN',
  'ON',
  'AND',
  'OR',
  'NOT',
  'IN',
  'LIKE',
  'BETWEEN',
  'IS NULL',
  'IS NOT NULL',
  'AS',
  'DISTINCT',
  'UNION',
  'UNION ALL',
  'WITH',
  'CASE',
  'WHEN',
  'THEN',
  'ELSE',
  'END',
  'ASC',
  'DESC',
  'count',
  'sum',
  'avg',
  'min',
  'max',
  'coalesce',
  'lower',
  'upper',
  'length',
  'substr',
  'round',
  'json_each',
  'json_extract',
  'date',
  'strftime',
];

export interface Table {
  name: string;
  columns: string[];
}

/** Words SQLite does not allow bare as table or column names. The engine keeps an identical list. */
const RESERVED = new Set(
  (
    'add all alter and as autoincrement between case cast check collate commit constraint create ' +
    'current_date current_time current_timestamp default deferrable delete distinct drop else ' +
    'escape except exists foreign from group having in index insert intersect into is isnull join ' +
    'limit not nothing notnull null on or order primary raise references returning select set ' +
    'table then to transaction union unique update using values when where'
  ).split(' '),
);

/** A name writable in SQL: with spaces, odd characters or a keyword it needs quotes. */
export const sqlName = (name: string): string =>
  /^[\p{L}_][\p{L}\p{N}_]*$/u.test(name) && !RESERVED.has(name.toLowerCase())
    ? name
    : `"${name.replaceAll('"', '""')}"`;

const mentions = (sql: string, name: string): boolean => {
  const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return new RegExp(`(^|[^\\p{L}\\p{N}_])${escaped}($|[^\\p{L}\\p{N}_])`, 'iu').test(sql);
};

/** Suggests keywords, and table and column names of the tables the query reads. */
export function sqlCompletions(tables: Table[]): CompletionSource {
  return (context) => {
    const word = context.matchBefore(/[\p{L}\p{N}_]*/u);
    if (!word) return null;
    const before = context.state.sliceDoc(Math.max(0, word.from - 100), word.from);
    const owner = /(?:([\p{L}\p{N}_]+)|"([^"]+)")\.$/u.exec(before);
    if (word.from === word.to && !owner && !context.explicit) return null;
    const column = (name: string, table: string): Completion => ({
      label: name,
      apply: sqlName(name),
      detail: table,
      type: 'property',
      boost: 2,
    });
    const columnsOf = (table: Table) => table.columns.map((name) => column(name, table.name));
    if (owner) {
      const wanted = (owner[1] ?? owner[2] ?? '').toLowerCase();
      const table = tables.find((one) => one.name.toLowerCase() === wanted);
      return table ? { from: word.from, options: columnsOf(table) } : null;
    }
    const sql = context.state.doc.toString();
    const read = tables.filter((table) => mentions(sql, table.name));
    const options: Completion[] = [
      ...(read.length ? read : tables).flatMap(columnsOf),
      ...tables.map(({ name }) => ({ label: name, apply: sqlName(name), type: 'type', boost: 1 })),
      ...KEYWORDS.map((label) => ({ label, type: 'keyword' })),
    ];
    return { from: word.from, options };
  };
}

/** The engine counts characters, while the editor counts UTF-16 units. */
export const offsetOf = (text: string, characters: number): number =>
  [...text].slice(0, characters).join('').length;

/** The number of fields to fill for `?` and `$1`, skipping strings and comments. */
export function countPlaceholders(sql: string): number {
  const bare = sql.replace(
    /'(?:[^']|'')*'|"(?:[^"]|"")*"|\[[^\]]*\]|`[^`]*`|--[^\n]*|\/\*[\s\S]*?\*\/|\{\{[^{}]*\}\}/g,
    ' ',
  );
  const numbered = [...bare.matchAll(/[?$](\d+)/g)].map((found) => Number(found[1]));
  return numbered.length ? Math.max(...numbered) : (bare.match(/\?/g)?.length ?? 0);
}
