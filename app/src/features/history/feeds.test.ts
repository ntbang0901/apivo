import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { HistoryEntry } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { entryOf } from '../../../tests/history';
import { EVERYTHING, feedOf, openFeed, PAGE, readMore, useFeeds } from './feeds';

const ids = (key = EVERYTHING) => feedOf(key)?.entries.map(({ id }) => id);
const page = (from: number, count = PAGE) =>
  Array.from({ length: count }, (_, index) => entryOf(from - index));

beforeEach(() => useFeeds.setState({}, true));

describe('danh sách lần gửi', () => {
  it('lần gửi mới lên đầu mà không phải đọc lại, và không bị lặp', async () => {
    const engine = fakeEngine({ 'history.list': () => [entryOf(1)] });
    await openFeed(EVERYTHING, {});
    engine.emit({ type: 'historyAdded', entry: entryOf(2) });
    engine.emit({ type: 'historyAdded', entry: entryOf(2) });
    expect(ids()).toEqual([2, 1]);
    expect(engine.paramsOf('history.list')).toHaveLength(1);
  });

  it('đang lọc thì hỏi lại phần ruột, vì giao diện không tự biết dòng nào khớp', async () => {
    let entries = [entryOf(1)];
    const engine = fakeEngine({ 'history.list': () => entries });
    await openFeed(EVERYTHING, { text: 'sach' });
    entries = [entryOf(3), entryOf(1)];
    engine.emit({ type: 'historyAdded', entry: entryOf(2) });
    engine.emit({ type: 'historyAdded', entry: entryOf(3) });
    await vi.waitFor(() => expect(ids()).toEqual([3, 1]));
    expect(engine.paramsOf('history.list')).toHaveLength(2);
  });

  it('danh sách của một request chỉ nhận lần gửi của chính nó', async () => {
    const engine = fakeEngine({ 'history.list': () => [] });
    await openFeed('a', { item: 'a' });
    engine.emit({ type: 'historyAdded', entry: entryOf(1, { item: 'b' }) });
    engine.emit({ type: 'historyAdded', entry: entryOf(2, { item: 'a' }) });
    expect(ids('a')).toEqual([2]);
  });

  it('cuộn tới đâu tải tới đó, đọc lại thì không mất các trang đã tải', async () => {
    const engine = fakeEngine({
      'history.list': ({ before, limit }) =>
        before ? page(before - 1, 5) : page(1000, Math.min(limit ?? 0, PAGE + 5)),
    });
    await openFeed(EVERYTHING, {});
    await Promise.all([readMore(EVERYTHING), readMore(EVERYTHING)]);
    expect(ids()).toHaveLength(PAGE + 5);
    expect(feedOf(EVERYTHING)?.more).toBe(false);
    engine.emit({ type: 'historyChanged' });
    await vi.waitFor(() =>
      expect(engine.paramsOf('history.list').at(-1)).toEqual({ limit: PAGE + 5 }),
    );
    expect(ids()).toHaveLength(PAGE + 5);
  });

  it('kết quả của bộ lọc cũ về trễ thì bị bỏ', async () => {
    let finishOld: (entries: HistoryEntry[]) => void = () => {};
    fakeEngine({
      'history.list': ({ text }) =>
        text === 's' ? new Promise((done) => (finishOld = done)) : [entryOf(7)],
    });
    const old = openFeed(EVERYTHING, { text: 's' });
    await openFeed(EVERYTHING, { text: 'sa' });
    finishOld([entryOf(9)]);
    await old;
    expect(ids()).toEqual([7]);
  });

  it('đọc hỏng thì vẫn giữ các dòng đang có và nói vì sao', async () => {
    let fails = false;
    const engine = fakeEngine({
      'history.list': () => {
        if (fails) throw new Error('ổ đĩa đầy');
        return [entryOf(1)];
      },
    });
    await openFeed(EVERYTHING, {});
    fails = true;
    engine.emit({ type: 'historyChanged' });
    await vi.waitFor(() => expect(feedOf(EVERYTHING)?.problem).toBe('Ổ đĩa đầy'));
    expect(ids()).toEqual([1]);
  });
});
