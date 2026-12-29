import { whileHere } from '@/engine/client';
import { t } from '@/i18n';

const writing = new Map<string, Promise<unknown>>();

/** The newly opened workspace may have an item with the same ID, which must not be written into. */
export function mustBeHere(isHere: () => boolean): void {
  if (!isHere()) throw new Error(t('You switched to another workspace before the app could save'));
}

/**
 * The app's writes to one file must go one at a time. Overlapping, the later sees a file different from what
 * it read and thinks someone edited it outside.
 */
export function inTurn<T>(id: string, work: (isHere: () => boolean) => Promise<T>): Promise<T> {
  const isHere = whileHere();
  const start = () => {
    mustBeHere(isHere);
    return work(isHere);
  };
  const before = writing.get(id) ?? Promise.resolve();
  const mine = before.then(start, start);
  writing.set(id, mine);
  const done = () => {
    if (writing.get(id) === mine) writing.delete(id);
  };
  mine.then(done, done);
  return mine;
}
