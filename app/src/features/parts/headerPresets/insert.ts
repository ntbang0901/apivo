import type { Field } from '@/engine/api';
import { looksSecret, soundsSecret } from '../secrets';

const same = (a: string, b: string): boolean => a.trim().toLowerCase() === b.trim().toLowerCase();

export interface Inserted {
  rows: Field[];
  added: string[];
  /** Names of existing headers whose value changed or that were turned back on. */
  changed: string[];
  /** Puts the inserted rows back as before, keeping what the user edited since. */
  undo: (now: Field[]) => Field[];
}

/** A header of the same name takes the preset's value in place; the rest go at the end. */
export function insertPreset(rows: Field[], preset: Field[]): Inserted {
  const next = [...rows];
  const appended = new Set<Field>();
  const replaced = new Map<Field, Field>();
  const [added, changed]: [string[], string[]] = [[], []];
  const used = new Set<number>();
  for (const header of preset) {
    const at = next.findIndex((row, index) => !used.has(index) && same(row.name, header.name));
    const old = next[at];
    if (!old) {
      const row = { ...header };
      used.add(next.push(row) - 1);
      appended.add(row);
      added.push(header.name);
      continue;
    }
    used.add(at);
    if (old.value === header.value && old.enabled === header.enabled) continue;
    const row = { ...old, value: header.value, enabled: header.enabled };
    next[at] = row;
    replaced.set(row, old);
    changed.push(old.name);
  }
  const undo = (now: Field[]) =>
    now.flatMap((row) => (appended.has(row) ? [] : [replaced.get(row) ?? row]));
  return { rows: next, added, changed, undo };
}

/** A literal password or token, so it will sit in a file the whole team reads. */
export function isWrittenSecret({ name, value }: Field): boolean {
  if (!value?.trim() || value.includes('{{')) return false;
  const isAuth = same(name, 'authorization') || same(name, 'cookie');
  return isAuth || soundsSecret(name) || looksSecret(value);
}
