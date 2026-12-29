import { describe, expect, it } from 'vitest';
import { keepPicked, NOTHING, pick } from './pick';

const ORDER = ['a', 'b', 'c', 'd'];

describe('selecting in the trash list', () => {
  it('Shift selects the range from the last clicked row, Cmd toggles single rows', () => {
    const first = pick(ORDER, NOTHING, 'c', 'one');
    const range = pick(ORDER, first, 'a', 'range');
    expect(range.ids).toEqual(['a', 'b', 'c']);
    expect(pick(ORDER, range, 'd', 'range').ids).toEqual(['c', 'd']);
    expect(pick(ORDER, range, 'b', 'toggle').ids).toEqual(['a', 'c']);
    expect(pick(ORDER, first, 'a', 'toggle').ids).toEqual(['a', 'c']);
  });

  it('when the selected row leaves the trash the one taking its place is selected', () => {
    const picked = pick(ORDER, NOTHING, 'b', 'one');
    expect(keepPicked(ORDER, ['a', 'c', 'd'], picked).ids).toEqual(['c']);
    expect(keepPicked(ORDER, ['a'], picked).ids).toEqual(['a']);
    expect(keepPicked(ORDER, [], picked)).toEqual(NOTHING);
    expect(keepPicked([], ORDER, NOTHING).ids).toEqual(['a']);
  });

  it('losing only part keeps the rest', () => {
    const picked = pick(ORDER, pick(ORDER, NOTHING, 'a', 'one'), 'c', 'range');
    expect(keepPicked(ORDER, ['b', 'c'], picked)).toEqual({
      ids: ['b', 'c'],
      cursor: 'c',
      anchor: 'b',
    });
  });
});
