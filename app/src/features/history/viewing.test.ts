import { beforeEach, describe, expect, it } from 'vitest';
import type { HistoryEntry } from '@/engine/api';
import { blankCollection, blankRequest } from '@/state/blank';
import { docOf, editDoc, forgetDoc, useDocs } from '@/state/docs';
import { showReport, useSends } from '@/state/send';
import { removeTab } from '@/state/tabs';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { entryOf, reportOf, sentOf } from '../../../tests/history';
import { moveTo } from '../../../tests/workspaces';
import { fillWorld, type Item } from '../../../tests/world';
import { removeSendOf } from './actions';
import { useFeeds } from './feeds';
import { openEntry } from './open';
import { ownerOf } from './owners';
import {
  restoreRequest,
  showNewest,
  shownEntry,
  showSend,
  stepSend,
  useViewings,
  viewingOf,
} from './viewing';

const SAVED = 'da-luu';
/** Bản nháp đã đóng mà chưa lưu. */
const CLOSED = 'nhap-da-dong';
let history: HistoryEntry[];
const url = (id: string) => {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'request' ? doc.url : undefined;
};
const shown = () => useSends.getState().reports[SAVED];
const draftIds = () =>
  Object.values(useDocs.getState().docs)
    .filter(({ saved }) => !saved)
    .map(({ id }) => id);
const world: Item[] = [
  { id: 'c', doc: { kind: 'collection', ...blankCollection('API') } },
  {
    id: SAVED,
    parent: 'c',
    open: true,
    doc: { kind: 'request', ...blankRequest({ name: 'Đơn hàng', url: 'https://a.test/file' }) },
  },
];
let engine: FakeEngine;

beforeEach(() => {
  history = [3, 2, 1].map((id) => entryOf(id, { item: SAVED }));
  useFeeds.setState({}, true);
  useViewings.setState({}, true);
  useSends.setState({ sending: {}, reports: {} });
  const drafts = [12, 11].map((id) => entryOf(id, { item: CLOSED }));
  const find = (id: number) =>
    [...history, ...drafts].find((entry) => entry.id === id) ?? entryOf(id);
  engine = fakeEngine({
    'history.list': ({ item, limit, before = 99 }) =>
      [...history, ...drafts].filter((one) => one.item === item && one.id < before).slice(0, limit),
    'history.open': ({ id }) => ({
      request: sentOf(find(id)),
      bodySaved: true,
      report: reportOf(crypto.randomUUID(), id),
    }),
    'history.remove': () => null,
    'history.request': ({ id }) => sentOf(find(id)),
  });
  fillWorld(world);
});

describe('mở một lần gửi', () => {
  it('của request đã lưu: chỉ đổi response, chữ đang soạn giữ nguyên', async () => {
    editDoc<'request'>(SAVED, { url: 'https://a.test/dang-soan' });
    await openEntry(entryOf(1, { item: SAVED }));
    expect(url(SAVED)).toBe('https://a.test/dang-soan');
    expect(shownEntry(SAVED)).toBe(1);
    expect(viewingOf(SAVED)?.isNewest).toBe(false);
  });

  it('của request chưa lưu: thành tab mới có đúng nội dung lúc gửi, bấm đúp không mở hai tab', async () => {
    const entry = entryOf(8, { item: 'da-dong' });
    await Promise.all([openEntry(entry, { preview: true }), openEntry(entry)]);
    const drafts = Object.values(useDocs.getState().docs).filter(({ saved }) => !saved);
    expect(drafts).toHaveLength(1);
    expect(url(drafts[0]?.id ?? '')).toBe('https://a.test/8');
  });

  it('mở lại lần nữa thì về tab cũ, nhưng tab đó đã sửa thì mở tab khác', async () => {
    const entry = entryOf(8);
    await openEntry(entry);
    await openEntry(entry);
    const [first] = Object.values(useDocs.getState().docs).filter(({ saved }) => !saved);
    editDoc<'request'>(first?.id ?? '', { url: 'https://a.test/sua' });
    await openEntry(entry);
    const drafts = Object.values(useDocs.getState().docs).filter(({ saved }) => !saved);
    expect(drafts.map(({ id }) => url(id))).toEqual(['https://a.test/sua', 'https://a.test/8']);
  });
});

describe('bản mở ra từ một lần gửi chưa lưu', () => {
  it('chưa sửa gì thì đóng tab là bỏ, đã sửa thì còn trong Nháp', async () => {
    await openEntry(entryOf(8));
    removeTab({ type: 'item', id: draftIds()[0] ?? '' });
    expect(draftIds()).toEqual([]);

    await openEntry(entryOf(8));
    const [id = ''] = draftIds();
    editDoc<'request'>(id, { url: 'https://a.test/sua' });
    removeTab({ type: 'item', id });
    expect(draftIds()).toEqual([id]);
  });

  it('đọc xong khi người dùng đã sang workspace khác thì không mở gì ở đó', async () => {
    let answer = () => {};
    const sent = { request: sentOf(entryOf(8)), bodySaved: true, report: reportOf('cu', 8) };
    fakeEngine({
      'history.open': () => new Promise((done) => (answer = () => done(sent))),
    });
    moveTo('a', world);
    const opening = openEntry(entryOf(8));
    moveTo('b', world);
    answer();
    await opening;
    expect(draftIds()).toEqual([]);
  });
});

describe('rời đi lúc đang xem lần gửi cũ', () => {
  it('đóng tab rồi mở lại thì thấy bản mới nhất', async () => {
    const live = reportOf('vua-gui', 3);
    showReport(SAVED, live);
    await showSend(SAVED, 1);
    forgetDoc(SAVED);
    expect(shown()).toBe(live);
  });

  it('chưa có bản mới nhất trong bộ nhớ thì để trống', async () => {
    await showSend(SAVED, 1);
    forgetDoc(SAVED);
    expect(shown()).toBeUndefined();
  });

  it('sang workspace khác có request cùng ID thì không lẫn, quay lại thì thấy bản mới nhất', async () => {
    const live = reportOf('cua-a', 3);
    moveTo('a', world);
    showReport(SAVED, live);
    await showSend(SAVED, 1);
    moveTo('b', world);
    expect(shown()).toBeUndefined();
    const other = reportOf('cua-b', 4);
    showReport(SAVED, other);
    moveTo('a', world);
    expect(shown()).toBe(live);
    moveTo('b', world);
    expect(shown()).toBe(other);
  });
});

describe('xem lần gửi cũ', () => {
  it('đi tới đi lui rồi về bản mới nhất, vốn còn trong bộ nhớ', async () => {
    const live = reportOf('vua-gui', 3);
    showReport(SAVED, live);
    await stepSend(SAVED, 1);
    expect(shownEntry(SAVED)).toBe(2);
    await stepSend(SAVED, 1);
    await stepSend(SAVED, 1);
    expect(shownEntry(SAVED)).toBe(1);
    await showNewest(SAVED);
    expect(useSends.getState().reports[SAVED]).toBe(live);
    expect(viewingOf(SAVED)).toBeNull();
  });

  it('app vừa mở lại nên chưa có kết quả nào thì bản mới nhất lấy từ lịch sử', async () => {
    await showSend(SAVED, 1);
    await showNewest(SAVED);
    expect(shownEntry(SAVED)).toBe(3);
    expect(viewingOf(SAVED)?.isNewest).toBe(true);
  });

  it('gửi lần mới thì thôi báo đang xem bản cũ', async () => {
    await showSend(SAVED, 1);
    showReport(SAVED, reportOf('moi', 4));
    expect(viewingOf(SAVED)).toBeNull();
  });

  it('của bản nháp đã đóng: lần trước, lần sau là của chính bản nháp đó', async () => {
    await openEntry(entryOf(12, { item: CLOSED }));
    const [tab = ''] = Object.keys(useDocs.getState().docs).filter((id) => id !== SAVED);
    expect(ownerOf(tab)).toBe(CLOSED);
    expect(viewingOf(tab)?.isNewest).toBe(true);
    await stepSend(tab, 1);
    expect(shownEntry(tab)).toBe(11);
    await showNewest(tab);
    expect(shownEntry(tab)).toBe(12);
    showReport(tab, reportOf('gui-moi', 19));
    expect(ownerOf(tab)).toBe(tab);
  });

  it('xóa lần đang xem thì sang lần ngay dưới, và không quay về nó được nữa', async () => {
    showReport(SAVED, reportOf('vua-gui', 3));
    await stepSend(SAVED, 1);
    await stepSend(SAVED, -1);
    history = history.filter(({ id }) => id !== 3);
    await removeSendOf(SAVED, 3);
    expect(shownEntry(SAVED)).toBe(2);
    await showNewest(SAVED);
    expect(shownEntry(SAVED)).toBe(2);
    await removeSendOf(SAVED, 3);
    expect(engine.paramsOf('history.remove')).toEqual([{ ids: [3] }]);
  });

  it('khôi phục request giữ tên trong file và bật cờ chưa lưu', async () => {
    await showSend(SAVED, 1);
    restoreRequest(SAVED);
    expect(url(SAVED)).toBe('https://a.test/1');
    expect(docOf(SAVED)?.doc.name).toBe('Đơn hàng');
    expect(docOf(SAVED)?.dirty).toBe(true);
  });
});
