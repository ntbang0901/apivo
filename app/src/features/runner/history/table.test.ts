import { beforeEach, describe, expect, it } from 'vitest';
import { blankCollection, blankRequest } from '@/state/blank';
import { runCounts, runEntry } from '../../../../tests/runs';
import { fillWorld } from '../../../../tests/world';
import { ANY, arrange, verdictOf } from './table';

beforeEach(() =>
  fillWorld([
    { id: 'kho', doc: { kind: 'collection', ...blankCollection('Kho') } },
    { id: 'xem', parent: 'kho', doc: { kind: 'request', ...blankRequest({ name: 'View' }) } },
    { id: 'khac', doc: { kind: 'collection', ...blankCollection('Khác') } },
  ]),
);

const list = [
  runEntry(1, { environmentName: 'Chạy thử', elapsed: 9000 }),
  runEntry(2, { targets: ['xem'], counts: runCounts({ failed: 2 }), name: 'View' }),
  runEntry(3, { targets: ['khac'], state: 'interrupted', name: 'Khác' }),
  runEntry(4, { targets: [], source: 'newman', name: 'Bản của Newman 🎯' }),
];
const ids = (wanted: Partial<typeof ANY>) =>
  arrange(list, { ...ANY, ...wanted }).map(({ id }) => id);

describe('the list of runs', () => {
  it('newest first, with a choice of order', () => {
    expect(ids({})).toEqual([4, 3, 2, 1]);
    expect(ids({ order: 'oldest' })).toEqual([1, 2, 3, 4]);
    expect(ids({ order: 'longest' })[0]).toBe(1);
    expect(ids({ order: 'worst' })[0]).toBe(2);
  });

  it('filtering by collection shows runs of a single request inside it too', () => {
    expect(ids({ collection: 'kho' })).toEqual([2, 1]);
    expect(ids({ collection: 'xem' })).toEqual([2, 1]);
    expect(ids({ collection: 'khac' })).toEqual([3]);
  });

  it('filters by environment, result, source, and searches without typing accents', () => {
    expect(ids({ environment: 'Chạy thử' })).toEqual([1]);
    expect(ids({ verdict: 'bad' })).toEqual([2]);
    expect(ids({ verdict: 'cut' })).toEqual([3]);
    expect(ids({ source: 'newman' })).toEqual([4]);
    expect(ids({ query: 'chay thu' })).toEqual([1]);
  });

  it('timeout or stopped on failure is failed, stopped by hand is incomplete', () => {
    expect(verdictOf(runEntry(1, { state: 'timedOut' }))).toBe('bad');
    expect(verdictOf(runEntry(1, { state: 'stoppedOnFailure' }))).toBe('bad');
    expect(verdictOf(runEntry(1, { state: 'stopped' }))).toBe('cut');
  });
});
