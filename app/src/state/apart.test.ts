import { beforeEach, expect, test } from 'vitest';
import type { SendReport } from '@/engine/api';
import { fakeEngine } from '../../tests/engine';
import { moveTo } from '../../tests/workspaces';
import { blankRequest } from './blank';
import { docOf, openDoc, useDocs } from './docs';
import { sendRequest, stopSend, useSends } from './send';

const doc = { kind: 'request' as const, ...blankRequest({ name: 'View' }) };
const reportOf = (id: string) => ({ id, state: 'answered' }) as SendReport;
const shown = () => useSends.getState().reports.xem?.id;

const goTo = (id: string) => moveTo(id, [{ id: 'xem', doc, open: true }]);

/** Lần gửi chỉ có trả lời khi test cho phép. */
function slowEngine() {
  const answers: ((report: SendReport) => void)[] = [];
  fakeEngine({ 'request.send': () => new Promise((done) => answers.push(done)) });
  return answers;
}

beforeEach(() => goTo('chung'));

test('response không hiện ở request cùng ID của workspace khác, và còn đó khi quay lại', async () => {
  const answers = slowEngine();
  goTo('a');
  const sent = sendRequest('xem');
  await expect.poll(() => answers.length).toBe(1);
  answers[0]?.(reportOf('của a'));
  await sent;
  expect(shown()).toBe('của a');
  goTo('b');
  expect(shown()).toBeUndefined();
  goTo('a');
  expect(shown()).toBe('của a');
});

test('trả lời tới trong lúc đang ở workspace khác thì vẫn nằm đúng chỗ', async () => {
  const answers = slowEngine();
  goTo('c');
  const sent = sendRequest('xem');
  await expect.poll(() => answers.length).toBe(1);
  goTo('d');
  answers[0]?.(reportOf('của c'));
  await sent;
  expect(shown()).toBeUndefined();
  goTo('c');
  expect(shown()).toBe('của c');
  expect(useSends.getState().sending).toEqual({});
});

test('đang nhận dần mà sang workspace khác thì quay lại vẫn thấy tới đâu và dừng nhận được', async () => {
  const answers: ((report: SendReport) => void)[] = [];
  const engine = fakeEngine({
    'request.send': () => new Promise((done) => answers.push(done)),
  });
  goTo('e');
  const sent = sendRequest('xem');
  await expect.poll(() => answers.length).toBe(1);
  goTo('f');
  const send = engine.paramsOf('request.send')[0]?.send ?? '';
  const event = { type: 'receiving', send, id: 'r', turn: 0, status: 200, done: false } as const;
  engine.emit({ ...event, bytes: 40, events: 2 });
  expect(useSends.getState().receiving).toEqual({});
  goTo('e');
  expect(useSends.getState().receiving.xem).toMatchObject({ bytes: 40, events: 2 });
  await stopSend('xem');
  expect(engine.paramsOf('request.stop')).toEqual([{ send }]);
  answers[0]?.(reportOf('của e'));
  await sent;
});

test('phần tử đọc xong sau khi đã đổi workspace thì bị bỏ', async () => {
  let answer: (found: unknown) => void = () => {};
  fakeEngine({ 'item.read': () => new Promise((done) => (answer = done as never)) });
  const reading = openDoc('khac');
  goTo('b');
  answer({ doc, revision: '1' });
  await reading;
  expect(docOf('khac')).toBeUndefined();
});

test('đọc hỏng sau khi đã đổi workspace thì không báo ở phần tử cùng ID', async () => {
  let refuse: (why: Error) => void = () => {};
  fakeEngine({ 'item.read': () => new Promise((_, fail) => (refuse = fail)) });
  const reading = openDoc('khac');
  goTo('b');
  refuse(new Error('không đọc được'));
  await reading;
  expect(useDocs.getState().problems).toEqual({});
});
