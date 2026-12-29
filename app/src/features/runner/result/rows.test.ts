import { describe, expect, it } from 'vitest';
import { itemInfo, runRow } from '../../../../tests/runs';
import { type Filter, lapsOf, linesOf, nextBad, openByDefault } from './rows';

const items = [
  itemInfo('Đăng nhập', ['Kho']),
  itemInfo('Xem sách', ['Kho', 'Sách']),
  itemInfo('Sửa sách', ['Kho', 'Sách']),
];
const view = (filter: Filter = 'all', query = '') => ({ filter, query, comparison: null });

/** Two iterations run together, their rows arriving interleaved. */
const rows = [
  runRow(0, { iteration: 0, item: 0 }),
  runRow(1, { iteration: 1, item: 0 }),
  runRow(2, { iteration: 1, item: 1, outcome: 'failed' }),
  runRow(3, { iteration: 0, item: 1, warnings: 1 }),
  runRow(4, { iteration: 0, item: 2, outcome: 'error' }),
];

const shown = (filter?: Filter, query?: string, isOpen = (_: number) => true) =>
  linesOf(lapsOf(rows, items, view(filter, query)), items, true, isOpen).map((line) =>
    line.type === 'lap'
      ? `iteration ${line.iteration + 1}: ${line.count}, ${line.bad} failed`
      : line.type === 'folder'
        ? line.name
        : line.row.seq,
  );

describe('result rows', () => {
  it('grouped by iteration then folder even when iterations interleave', () => {
    expect(shown()).toEqual([
      'iteration 1: 3, 1 failed',
      0,
      'Sách',
      3,
      4,
      'iteration 2: 2, 1 failed',
      1,
      'Sách',
      2,
    ]);
  });

  it('filtering by result and by name without accents', () => {
    expect(shown('error')).toEqual(['iteration 1: 1, 1 failed', 'Sách', 4]);
    expect(shown('warned')).toEqual(['iteration 1: 1, 0 failed', 'Sách', 3]);
    expect(shown('all', 'dang nhap')).toEqual([
      'iteration 1: 1, 0 failed',
      0,
      'iteration 2: 1, 0 failed',
      1,
    ]);
    expect(shown('skipped')).toEqual([]);
  });

  it('shows only the rows newly failed since the last run', () => {
    const comparison = { broken: [2], fixed: [], slower: [] } as never;
    const laps = lapsOf(rows, items, { filter: 'broken', query: '', comparison });
    expect([...laps.keys()]).toEqual([1]);
  });

  it('a folded iteration is just its name row', () => {
    expect(shown('all', '', (lap) => lap === 1)[1]).toBe('iteration 2: 2, 1 failed');
  });

  it('with many iterations only the first failed one opens', () => {
    const many = Array.from({ length: 9 }, (_, seq) =>
      runRow(seq, { iteration: seq, outcome: seq === 4 ? 'failed' : 'passed' }),
    );
    const isOpen = openByDefault(lapsOf(many, items, view()));
    expect([...many.keys()].filter(isOpen)).toEqual([4]);
  });

  it('goes to the next failed row, wrapping around', () => {
    const laps = lapsOf(rows, items, view());
    expect(nextBad(laps, null, 1)?.seq).toBe(4);
    expect(nextBad(laps, 4, 1)?.seq).toBe(2);
    expect(nextBad(laps, 2, 1)?.seq).toBe(4);
    expect(nextBad(laps, null, -1)?.seq).toBe(2);
    expect(nextBad(lapsOf(rows, items, view('passed')), null, 1)).toBeNull();
  });
});
