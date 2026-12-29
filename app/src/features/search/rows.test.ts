import { describe, expect, it } from 'vitest';
import type { SearchHit, SearchItem, SearchResult } from '@/engine/api';
import { choiceOf, countChosen, keyOf, rowsOf, skippedPlaces, toggled } from './rows';

const hit = (pointer: string, change: Partial<SearchHit> = {}): SearchHit => ({
  place: 'address',
  pointer,
  names: [],
  line: null,
  from: 0,
  to: 2,
  before: '',
  text: 'v1',
  after: '',
  next: 'v2',
  secret: false,
  ...change,
});
const item = (id: string, hits: SearchHit[], total = hits.length): SearchItem => ({
  id,
  kind: 'request',
  name: id,
  path: [],
  method: 'GET',
  unsaved: false,
  hits,
  total,
});
const list = item('list', [hit('/url'), hit('/docs')]);
const login = item('login', [hit('/url'), hit('/auth/token', { secret: true })]);
const result: SearchResult = {
  items: [list, login],
  total: 4,
  totalItems: 2,
  replaceable: 3,
  skipped: [],
  unread: [],
  presets: [],
  stamp: 's',
};
const row = (of: SearchItem, at?: number) => {
  const one = at === undefined ? undefined : of.hits[at];
  return one
    ? { type: 'hit' as const, key: keyOf(of.id, one), item: of, hit: one }
    : { type: 'item' as const, key: of.id, item: of };
};

describe('the list of search results', () => {
  it('grouped by item, a collapsed item is one row', () => {
    expect(rowsOf(result, {}).map(({ type }) => type)).toEqual([
      'item',
      'hit',
      'hit',
      'item',
      'hit',
      'hit',
    ]);
    expect(rowsOf(result, { list: true }).map(({ key }) => key.split(' ')[0])).toEqual([
      'list',
      'login',
      'login',
      'login',
    ]);
  });

  it('an item not shown in full has a row saying how many remain', () => {
    const cut = { ...result, items: [item('list', [hit('/url')], 5)] };
    expect(rowsOf(cut, {}).at(-1)).toMatchObject({ type: 'more', count: 4 });
  });

  it('counts the places to replace correctly after unchecking a row then the whole item', () => {
    expect(countChosen(result, {})).toBe(3);
    const one = toggled({}, row(list, 0), false);
    expect(countChosen(result, one)).toBe(2);
    expect(choiceOf(list, one)).toBe('some');
    expect(skippedPlaces(result, one)).toEqual([
      { id: 'list', hits: [{ pointer: '/url', from: 0 }] },
    ]);
    const both = toggled(one, row(list), false);
    expect(countChosen(result, both)).toBe(1);
    expect(choiceOf(list, both)).toBe('none');
    expect(skippedPlaces(result, both)).toEqual([{ id: 'list' }]);
  });

  it('rechecking one row of an unchecked item replaces only that row', () => {
    const none = toggled({}, row(list), false);
    const back = toggled(none, row(list, 1), true);
    expect(countChosen(result, back)).toBe(2);
    expect(choiceOf(list, back)).toBe('some');
  });
});
