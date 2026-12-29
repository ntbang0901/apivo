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

/** A send only gets an answer when the test allows it. */
function slowEngine() {
  const answers: ((report: SendReport) => void)[] = [];
  fakeEngine({ 'request.send': () => new Promise((done) => answers.push(done)) });
  return answers;
}

beforeEach(() => goTo('chung'));

test('a response does not show on a same-ID request of another workspace, and is there on return', async () => {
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

test('an answer arriving while in another workspace still lands in the right place', async () => {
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

test('switching workspaces mid-stream, coming back shows progress and can stop it', async () => {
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

test('an item read after the workspace changed is dropped', async () => {
  let answer: (found: unknown) => void = () => {};
  fakeEngine({ 'item.read': () => new Promise((done) => (answer = done as never)) });
  const reading = openDoc('khac');
  goTo('b');
  answer({ doc, revision: '1' });
  await reading;
  expect(docOf('khac')).toBeUndefined();
});

test('a read failing after the workspace changed is not reported on a same-ID item', async () => {
  let refuse: (why: Error) => void = () => {};
  fakeEngine({ 'item.read': () => new Promise((_, fail) => (refuse = fail)) });
  const reading = openDoc('khac');
  goTo('b');
  refuse(new Error('không đọc được'));
  await reading;
  expect(useDocs.getState().problems).toEqual({});
});
