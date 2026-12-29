import type { BodyDoc } from '@/engine/api';

/** A variable outside quotes makes JSON unreadable, so a number stands in temporarily. */
const BARE = /("(?:[^"\\]|\\.)*")|\{\{[^{}]*\}\}/g;

/**
 * A whole JSON block pasted into a form name cell: exactly one row with text, empty value, and a name that is
 * a JSON object or array. Returns the block verbatim.
 */
export function jsonInKey(body: BodyDoc): string | null {
  if (body.type !== 'form' && body.type !== 'multipart') return null;
  const rows =
    body.type === 'form'
      ? body.form.map((row) => ({ name: row.name, value: row.value ?? '' }))
      : body.parts.map((part) => ({ name: part.name, value: part.value + part.files.join('') }));
  const written = rows.filter(({ name, value }) => name || value);
  const [only] = written;
  if (written.length !== 1 || !only || only.value || !/^\s*[{[]/.test(only.name)) return null;
  try {
    JSON.parse(only.name.replace(BARE, (_, quoted) => quoted ?? '0'));
    return only.name;
  } catch {
    return null;
  }
}
