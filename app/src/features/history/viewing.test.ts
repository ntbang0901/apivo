import { beforeEach, describe, expect, it } from 'vitest';
import type { HistoryEntry } from '@/engine/api';
import { blankCollection, blankRequest } from '@/state/blank';
import { docOf, editDoc, useDocs } from '@/state/docs';
import { showReport, useSends } from '@/state/send';
import { useTree } from '@/state/tree';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { entryOf, reportOf, sentOf } from '../../../tests/history';
import { fillWorld } from '../../../tests/world';
import { useFeeds } from './feeds';
import { openEntry } from './open';
import { resend } from './resend';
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
const history: HistoryEntry[] = [3, 2, 1].map((id) => entryOf(id, { item: SAVED }));
const url = (id: string) => {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'request' ? doc.url : undefined;
};
let engine: FakeEngine;

beforeEach(() => {
  let reports = 0;
  useFeeds.setState({}, true);
  useViewings.setState({}, true);
  useSends.setState({ sending: {}, reports: {} });
  const find = (id: number) => history.find((entry) => entry.id === id) ?? entryOf(id);
  engine = fakeEngine({
    'history.list': ({ item, limit, before = 99 }) =>
      history.filter((one) => one.item === item && one.id < before).slice(0, limit),
    'history.open': ({ id }) => ({
      request: sentOf(find(id)),
      bodySaved: true,
      report: reportOf(`mo-lai-${++reports}`, id),
    }),
    'history.request': ({ id }) => sentOf(find(id)),
    'request.send': () => reportOf('gui-lai', 9),
  });
  fillWorld([
    { id: 'c', doc: { kind: 'collection', ...blankCollection('API') } },
    {
      id: SAVED,
      parent: 'c',
      open: true,
      doc: { kind: 'request', ...blankRequest({ name: 'Đơn hàng', url: 'https://a.test/file' }) },
    },
  ]);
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

  it('khôi phục request giữ tên trong file và bật cờ chưa lưu', async () => {
    await showSend(SAVED, 1);
    restoreRequest(SAVED);
    expect(url(SAVED)).toBe('https://a.test/1');
    expect(docOf(SAVED)?.doc.name).toBe('Đơn hàng');
    expect(docOf(SAVED)?.dirty).toBe(true);
  });
});

describe('gửi lại', () => {
  it('lần lượt theo thứ tự đã gửi, bằng đúng nội dung cũ', async () => {
    await resend([3, 1, 2]);
    const sent = engine.paramsOf('request.send');
    expect(sent.map(({ request }) => request.doc.url)).toEqual([
      'https://a.test/1',
      'https://a.test/2',
      'https://a.test/3',
    ]);
    expect(sent[0]?.request.item).toBe(SAVED);
  });

  it('request đã xóa khỏi cây thì vẫn gửi lại được', async () => {
    useTree.setState({ nodes: {} });
    await resend([1, 2]);
    expect(engine.paramsOf('request.send')[0]?.request.item).toBeUndefined();
  });
});
