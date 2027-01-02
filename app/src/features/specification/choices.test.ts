import { describe, expect, it } from 'vitest';
import type { SpecChange, SpecPart } from '@/engine/api';
import { applyLabel, keyOf, NO_CHOICES, rowsOf, toApply, toggled } from './choices';
import { summary } from './words';

const part = (
  area: SpecPart['area'],
  name: string,
  what: SpecPart['what'] = 'added',
): SpecPart => ({
  area,
  name,
  what,
  mine: null,
  theirs: null,
});

const change = (n: number, kind: SpecChange['kind'], sample = false): SpecChange => ({
  n,
  kind,
  id: `r${n}`,
  at: `GET /${n}`,
  name: `R${n}`,
  method: 'GET',
  parts: [part('param', 'a')],
  folders: [],
  sample,
  candidates: [],
});

const changes = [
  change(1, 'update'),
  change(2, 'decision'),
  change(3, 'new'),
  change(4, 'gone'),
  change(5, 'update', true),
];

describe('what gets applied', () => {
  it('takes changes and new requests, and settles no decision nobody made', () => {
    const order = toApply('c', changes, NO_CHOICES);
    expect(order.changes).toEqual([1, 3, 5]);
    expect(order.keep).toEqual([]);
    expect(applyLabel(order)).toBe('Apply 3 changes');
  });

  it('follows the answers, which stay with their change when numbers move', () => {
    const [update, decision, added] = changes;
    if (!update || !decision || !added) throw new Error('no changes');
    const choices = {
      ...NO_CHOICES,
      off: toggled(new Set(), keyOf(update), true),
      theirs: toggled(new Set(), keyOf(decision), true),
      leftOut: toggled(new Set(), keyOf(added), true),
    };
    const renumbered = changes.map((one) => ({ ...one, n: one.n + 10 }));
    const order = toApply('c', renumbered, choices);
    expect(order.changes).toEqual([12, 15]);
    expect(order.keep).toEqual([]);
    expect(order.leaveOut).toEqual([13]);
  });

  it('does not promise changes when there are only versions to keep', () => {
    const decision = change(2, 'decision');
    const mine = { ...NO_CHOICES, mine: new Set([keyOf(decision)]) };
    const order = toApply('c', [decision, change(4, 'gone')], mine);
    expect(order.keep).toEqual([2]);
    expect(applyLabel(order)).toBe('Keep my versions');
    expect(applyLabel(toApply('c', [decision], NO_CHOICES))).toBe('Done');
    expect(applyLabel(toApply('c', [change(4, 'gone')], NO_CHOICES))).toBe('Done');
  });
});

describe('the list', () => {
  it('groups by what has to be done and folds a group to its head', () => {
    const rows = rowsOf(changes, new Set(['sample']));
    const told = rows.map((row) => ('change' in row ? row.change.n : `${row.group} ${row.count}`));
    expect(told).toEqual(['decide 1', 2, 'changed 1', 1, 'new 1', 3, 'gone 1', 4, 'sample 1']);
  });

  it('counts parts alike together', () => {
    const parts = [part('param', 'a'), part('param', 'b'), part('url', '', 'changed')];
    expect(summary(parts)).toBe('2 parameters added, URL changed');
  });
});
