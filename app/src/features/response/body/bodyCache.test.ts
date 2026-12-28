import { beforeEach, expect, test, vi } from 'vitest';
import type { SendReport, ViewInfo } from '@/engine/api';
import { clearReport, showReport, useSends } from '@/state/send';
import { watchSlack } from '@/state/slack';
import { useTabs } from '@/state/tabs';
import { fakeEngine } from '../../../../tests/engine';
import { dropBodies, expectBody } from './bodyCache';
import { readAhead, type Wanted } from './useBody';

const MB = 1024 * 1024;

const wanted = (id: string): Wanted => ({
  view: { id, contentType: 'text/plain', jsonFirst: false },
  xpath: null,
});

const report = (id: string): SendReport => ({ id }) as SendReport;

/** Những tab đang mở, như khung tab ghi lại. */
function open(...ids: string[]) {
  const tabs = ids.map((id) => ({ id: `item:${id}`, data: { type: 'item', id } }));
  useTabs.setState({ model: { version: 1, root: { type: 'tabset', id: 'main', tabs } } });
}

/** Mỗi response ở một tab riêng. */
function view(...ids: string[]) {
  open(...ids);
  for (const id of ids) showReport(id, report(id));
}

/** `sizes` là số ký tự của từng response. Trả về những response đã phải đọc từ phần ruột. */
function served(sizes: Record<string, number> = {}) {
  const engine = fakeEngine({
    'response.view': ({ view }) =>
      ({ kind: 'text', parts: 1, length: sizes[view.id] ?? 10 }) as ViewInfo,
    'response.part': () => 'chữ',
  });
  return async (...ids: string[]) => {
    const before = engine.paramsOf('response.view').length;
    for (const id of ids) await readAhead(wanted(id));
    return engine
      .paramsOf('response.view')
      .slice(before)
      .map(({ view }) => view.id);
  };
}

beforeEach(() => {
  open();
  useSends.setState({ reports: {}, sending: {} });
  dropBodies();
});

test('gửi lại thì body của lần trước được bỏ, body của tab khác còn nguyên', async () => {
  const read = served();
  open('a', 'b');
  showReport('a', report('a1'));
  showReport('b', report('b1'));
  await read('a1', 'b1');

  showReport('a', report('a2'));
  await read('a2');

  expect(await read('b1', 'a2', 'a1')).toEqual(['a1']);
});

test('đóng tab thì body của nó được bỏ', async () => {
  const read = served();
  open('a', 'b');
  showReport('a', report('c1'));
  showReport('b', report('d1'));
  await read('c1', 'd1');

  open('b');

  expect(await read('d1', 'c1')).toEqual(['c1']);
});

test('response mà tab khác còn đang xem thì chưa bỏ', async () => {
  const read = served();
  open('a', 'b');
  showReport('a', report('e1'));
  showReport('b', report('e1'));
  await read('e1');

  open('b');
  expect(await read('e1')).toEqual([]);
  open();
  expect(await read('e1')).toEqual(['e1']);
});

test('kết quả bị xóa khỏi chỗ đang xem, không qua đóng tab, thì body cũng được bỏ', async () => {
  const read = served();
  view('run');
  await read('run');
  clearReport('run');
  expect(await read('run')).toEqual(['run']);
});

test('một body lớn không được giữ kèm những body lớn khác', async () => {
  const sizes = { g1: 9 * MB, g2: 9 * MB, g3: 10, g4: 10 };
  const read = served(sizes);
  view('g1', 'g2', 'g3', 'g4');
  await read('g1', 'g3', 'g4');
  expect(await read('g3', 'g1')).toEqual([]);
  await read('g2');
  expect(await read('g2', 'g1')).toEqual(['g1']);
});

test('body vừa đọc luôn được giữ, dù một mình nó đã quá mức', async () => {
  const read = served({ h1: 100 * MB });
  view('h1');
  await read('h1');
  expect(await read('h1')).toEqual([]);
});

test('body đọc xong khi tab đã đóng thì không giữ', async () => {
  const read = served();
  view('i1');
  const reading = read('i1');
  open();
  await reading;
  view('i1');
  expect(await read('i1')).toEqual(['i1']);
});

test('đóng tab lúc đang gửi thì body về sau cũng không ở lại, tab còn mở thì có ngay', async () => {
  const read = served();
  const sending = { startedAt: 0, send: 's' };
  const answer = async (id: string) => {
    expectBody(id, id);
    await read(id);
    showReport(id, report(id));
    useSends.setState({ sending: {} });
  };
  open('j1');
  useSends.setState({ sending: { j1: sending } });
  await answer('j1');
  expect(await read('j1')).toEqual([]);

  useSends.setState({ sending: { j2: sending } });
  await answer('j2');
  open('j1', 'j2');
  expect(await read('j2')).toEqual(['j2']);
});

test('bấm gửi lại giữa chừng thì body của lần bị bỏ không ở lại', async () => {
  const read = served();
  open('k');
  useSends.setState({ sending: { k: { startedAt: 0, send: 's1' } } });
  expectBody('k1', 'k');
  await read('k1');
  showReport('k', report('k2'));
  useSends.setState({ sending: {} });
  expect(await read('k1')).toEqual(['k1']);
});

test('lúc rảnh thì giữ body cỡ thường vừa xem, bỏ body lớn và những body cũ hơn', async () => {
  const read = served({ cũ: 2 * MB, lớn: 9 * MB, vừa: 3 * MB });
  view('cũ', 'lớn', 'vừa', 'nhỏ');
  await read('cũ', 'lớn', 'vừa', 'nhỏ');

  vi.useFakeTimers();
  const stop = watchSlack();
  vi.advanceTimersByTime(4 * 60_000);
  stop();
  vi.useRealTimers();

  expect(await read('nhỏ', 'vừa')).toEqual([]);
  expect(await read('cũ', 'lớn')).toEqual(['cũ', 'lớn']);
});
