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

describe('danh sách các lần chạy', () => {
  it('mới đứng trước, đổi được cách xếp', () => {
    expect(ids({})).toEqual([4, 3, 2, 1]);
    expect(ids({ order: 'oldest' })).toEqual([1, 2, 3, 4]);
    expect(ids({ order: 'longest' })[0]).toBe(1);
    expect(ids({ order: 'worst' })[0]).toBe(2);
  });

  it('lọc theo collection thì thấy cả lần chỉ chạy một request trong đó', () => {
    expect(ids({ collection: 'kho' })).toEqual([2, 1]);
    expect(ids({ collection: 'xem' })).toEqual([2, 1]);
    expect(ids({ collection: 'khac' })).toEqual([3]);
  });

  it('lọc theo môi trường, kết quả, nguồn, và tìm không cần gõ dấu', () => {
    expect(ids({ environment: 'Chạy thử' })).toEqual([1]);
    expect(ids({ verdict: 'bad' })).toEqual([2]);
    expect(ids({ verdict: 'cut' })).toEqual([3]);
    expect(ids({ source: 'newman' })).toEqual([4]);
    expect(ids({ query: 'chay thu' })).toEqual([1]);
  });

  it('hết giờ hay dừng vì hỏng là hỏng, còn tự dừng thì là chưa chạy hết', () => {
    expect(verdictOf(runEntry(1, { state: 'timedOut' }))).toBe('bad');
    expect(verdictOf(runEntry(1, { state: 'stoppedOnFailure' }))).toBe('bad');
    expect(verdictOf(runEntry(1, { state: 'stopped' }))).toBe('cut');
  });
});
