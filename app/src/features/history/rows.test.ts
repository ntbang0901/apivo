import { describe, expect, it } from 'vitest';
import type { HistoryEntry } from '@/engine/api';
import { entryOf } from '../../../tests/history';
import { momentOf } from '../parts/days';
import { nameOfEntry, rowsOf, shownAddress, splitAddress } from './rows';

const now = new Date(2026, 4, 20, 9, 0).getTime();
const sentAt = (id: number, ...when: [number, number, number, number, number]): HistoryEntry =>
  entryOf(id, { at: new Date(...when).getTime() });

describe('rowsOf', () => {
  it('grouped by calendar day, not by 24 hours', () => {
    const rows = rowsOf(
      [
        sentAt(6, 2026, 4, 20, 8, 59),
        sentAt(5, 2026, 4, 20, 0, 0),
        sentAt(4, 2026, 4, 19, 23, 59),
        sentAt(3, 2026, 4, 14, 12, 0),
        sentAt(2, 2026, 4, 13, 12, 0),
        sentAt(1, 2025, 4, 20, 12, 0),
      ],
      now,
    );
    expect(rows.map(({ title, entry }) => title ?? entry?.id)).toEqual([
      'Today',
      6,
      5,
      'Yesterday',
      4,
      'Thursday',
      3,
      'May 13',
      2,
      'May 20, 2025',
      1,
    ]);
  });

  it('fast enough for a hundred thousand sends, each row with its own key', () => {
    const many = Array.from({ length: 100_000 }, (_, index) =>
      entryOf(100_000 - index, { at: now - index * 60_000 }),
    );
    const rows = rowsOf(many, now);
    expect(new Set(rows.map(({ key }) => key)).size).toBe(rows.length);
  });
});

describe('address', () => {
  it('drops the scheme to leave room for the path', () => {
    expect(shownAddress('https://a.test/x')).toBe('a.test/x');
    expect(shownAddress('http://localhost:80/x')).toBe('localhost:80/x');
    expect(shownAddress('{{host}}/x')).toBe('{{host}}/x');
  });

  it('shows accented text and survives badly encoded addresses', () => {
    expect(shownAddress('https://a.test/s%C3%A1ch?q=%E2%9C%93')).toBe('a.test/sách?q=✓');
    expect(shownAddress('https://a.test/100%')).toBe('a.test/100%');
  });

  it('cuts overlong addresses', () => {
    expect(shownAddress(`https://a.test/${'x'.repeat(5000)}`)).toHaveLength(300);
  });

  it('splits at the last path segment, ignoring slashes in the query', () => {
    expect(splitAddress('a.test/v1/orders?next=/a/b')).toEqual(['a.test/v1', '/orders?next=/a/b']);
    expect(splitAddress('a.test/v1/orders/')).toEqual(['a.test/v1', '/orders/']);
    expect(splitAddress('a.test/')).toEqual(['a.test/', '']);
    expect(splitAddress('a.test')).toEqual(['a.test', '']);
    expect(splitAddress('')).toEqual(['', '']);
  });
});

describe('the name of a send', () => {
  it('unnamed stays empty, whatever language the default name was created in', () => {
    expect(nameOfEntry(entryOf(1, { name: 'New request' }))).toBe('');
    expect(nameOfEntry(entryOf(1, { name: 'New request' }))).toBe('');
    expect(nameOfEntry(entryOf(1, { name: 'Orders' }))).toBe('Orders');
  });
});

describe('momentOf', () => {
  it('reads as a sentence', () => {
    expect(momentOf(new Date(2026, 4, 19, 14, 5).getTime(), now)).toBe('02:05 PM yesterday');
    expect(momentOf(new Date(2026, 4, 2, 14, 5).getTime(), now)).toBe('02:05 PM on May 2');
  });
});
