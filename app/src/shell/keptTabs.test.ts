import { expect, test } from 'vitest';
import { keptTabs, LINGER } from './keptTabs';

const MB = 1024 * 1024;

interface Case {
  mounted?: string;
  visible?: string;
  idle?: boolean;
  /** How long a tab has been hidden. Unlisted means just now. */
  away?: Record<string, number>;
  /** The tabs that are not requests. */
  holding?: string;
}

/** The first of `recent` is the tab being viewed. A tab with no size listed is light. */
function kept(
  recent: string,
  sizes: Record<string, number> = {},
  { mounted = recent, visible = recent[0] ?? '', idle = false, away = {}, holding = '' }: Case = {},
): string {
  return keptTabs({
    recent: [...recent],
    mounted: new Set(mounted),
    visible: new Set(visible),
    weigh: (key) => sizes[key] ?? 1000,
    awayFor: (key) => away[key] ?? 0,
    canRest: (key) => !holding.includes(key),
    idle,
  }).join('');
}

test('up to 12 light tabs stay so switching is instant, however long they were hidden', () => {
  expect(kept('abcdefghijklmn', {}, { away: { c: LINGER * 9 } })).toBe('abcdefghijkl');
});

test('a tab with a large body just viewed is kept, so coming back needs no rebuild', () => {
  expect(kept('abcd', { b: 5 * MB, c: 8 * MB })).toBe('abcd');
});

test('a tab with a large body not viewed for long is removed, and light ones after it stay', () => {
  expect(kept('abcd', { c: 5 * MB }, { away: { c: LINGER } })).toBe('abd');
});

test('among several large bodies only as many as fit are kept, counted from the latest viewed', () => {
  const sizes = { b: 10 * MB, c: 10 * MB, d: 10 * MB };
  expect(kept('abcde', sizes)).toBe('abce');
});

test('the tab being viewed and the one before it are always kept, however heavy', () => {
  const sizes = { a: 90 * MB, b: 90 * MB, c: 2 * MB };
  expect(kept('abc', sizes)).toBe('ab');
});

test('every tab that is showing is kept', () => {
  const sizes = { a: 90 * MB, d: 90 * MB };
  expect(kept('abcd', sizes, { visible: 'ad' })).toBe('abcd');
});

test('a tab never drawn is not drawn ahead while hidden', () => {
  expect(kept('abcd', {}, { mounted: 'c' })).toBe('ac');
});

test('while idle only heavy hidden tabs are removed, and light ones stay', () => {
  expect(kept('abc', { b: 5 * MB }, { idle: true })).toBe('ac');
});

test('while idle only a few recent request tabs remain, and other kinds stay since some state lives only in them', () => {
  expect(kept('abcdefghij', {}, { idle: true, holding: 'gi' })).toBe('abcdgi');
});
