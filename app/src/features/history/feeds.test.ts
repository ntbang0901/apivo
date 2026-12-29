import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { HistoryEntry } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { entryOf } from '../../../tests/history';
import { EVERYTHING, feedOf, openFeed, PAGE, readMore, useFeeds } from './feeds';

const ids = (key = EVERYTHING) => feedOf(key)?.entries.map(({ id }) => id);
const page = (from: number, count = PAGE) =>
  Array.from({ length: count }, (_, index) => entryOf(from - index));

beforeEach(() => useFeeds.setState({}, true));

describe('the list of sends', () => {
  it('a new send comes to the top without rereading, and is not duplicated', async () => {
    const engine = fakeEngine({ 'history.list': () => [entryOf(1)] });
    await openFeed(EVERYTHING, {});
    engine.emit({ type: 'historyAdded', entry: entryOf(2) });
    engine.emit({ type: 'historyAdded', entry: entryOf(2) });
    expect(ids()).toEqual([2, 1]);
    expect(engine.paramsOf('history.list')).toHaveLength(1);
  });

  it('while filtering it asks the engine again, since the interface cannot tell which rows match', async () => {
    let entries = [entryOf(1)];
    const engine = fakeEngine({ 'history.list': () => entries });
    await openFeed(EVERYTHING, { text: 'sach' });
    entries = [entryOf(3), entryOf(1)];
    engine.emit({ type: 'historyAdded', entry: entryOf(2) });
    engine.emit({ type: 'historyAdded', entry: entryOf(3) });
    await vi.waitFor(() => expect(ids()).toEqual([3, 1]));
    expect(engine.paramsOf('history.list')).toHaveLength(2);
  });

  it("one request's list only takes its own sends", async () => {
    const engine = fakeEngine({ 'history.list': () => [] });
    await openFeed('a', { item: 'a' });
    engine.emit({ type: 'historyAdded', entry: entryOf(1, { item: 'b' }) });
    engine.emit({ type: 'historyAdded', entry: entryOf(2, { item: 'a' }) });
    expect(ids('a')).toEqual([2]);
  });

  it('loads as you scroll, and rereading does not lose loaded pages', async () => {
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

  it('results of an old filter arriving late are dropped', async () => {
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

  it('a failed read keeps the current rows and says why', async () => {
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
