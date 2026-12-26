import { beforeEach, describe, expect, it } from 'vitest';
import type { HistoryEntry } from '@/engine/api';
import { blankCollection, blankRequest } from '@/state/blank';
import { useDocs } from '@/state/docs';
import { useSends } from '@/state/send';
import { useSession } from '@/state/session';
import { useTree } from '@/state/tree';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { entryOf, reportOf, sentOf } from '../../../tests/history';
import { fillWorld } from '../../../tests/world';
import { ownerOf } from './owners';
import { resend, useResending } from './resend';
import { useViewings } from './viewing';

const SAVED = 'da-luu';
const history: HistoryEntry[] = [3, 2, 1].map((id) => entryOf(id, { item: SAVED }));
const find = (id: number) => history.find((one) => one.id === id) ?? entryOf(id, { item: 'nhap' });
let engine: FakeEngine;
let whileSending: () => void;

beforeEach(() => {
  whileSending = () => {};
  useViewings.setState({}, true);
  useSends.setState({ sending: {}, reports: {} });
  engine = fakeEngine({
    'history.request': ({ id }) => sentOf(find(id)),
    'request.send': () => {
      whileSending();
      return reportOf('gui-lai', 9);
    },
  });
  fillWorld([
    { id: 'c', doc: { kind: 'collection', ...blankCollection('API') } },
    { id: SAVED, parent: 'c', doc: { kind: 'request', ...blankRequest() } },
  ]);
});

const sent = () => engine.paramsOf('request.send').map(({ request }) => request);

describe('gửi lại', () => {
  it('lần lượt theo thứ tự đã gửi, bằng đúng nội dung cũ', async () => {
    await resend([3, 1, 2]);
    expect(sent().map(({ doc }) => doc.url)).toEqual([
      'https://a.test/1',
      'https://a.test/2',
      'https://a.test/3',
    ]);
    expect(sent()[0]?.item).toBe(SAVED);
  });

  it('request đã xóa khỏi cây thì vẫn gửi lại được', async () => {
    useTree.setState({ nodes: {} });
    await resend([1, 2]);
    expect(sent()[0]?.item).toBeUndefined();
  });

  it('của bản nháp thì lần mới vẫn nằm trong các lần gửi của bản nháp đó', async () => {
    await resend([8]);
    expect(sent()[0]?.draft).toBe('nhap');
    const [tab = ''] = Object.keys(useDocs.getState().docs);
    expect(tab).not.toBe('nhap');
    expect(ownerOf(tab)).toBe('nhap');
  });

  it('chuyển workspace giữa chừng thì không gửi tiếp những lần còn lại', async () => {
    whileSending = () => useSession.setState({ workspace: { id: 'khac' } as never });
    await resend([1, 2, 3]);
    expect(sent()).toHaveLength(1);
    expect(useResending.getState().now).toBeNull();
  });
});
