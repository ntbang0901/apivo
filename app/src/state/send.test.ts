import { expect, it } from 'vitest';
import type { SendReport } from '@/engine/api';
import { fakeEngine } from '../../tests/engine';
import { sendReport } from '../../tests/report';
import { fillWorld } from '../../tests/world';
import { carryReport } from '../shell/saving';
import { blankRequest } from './blank';
import { type OpenDoc, useDocs } from './docs';
import { cancelSend, sendRequest, tabOfSend, useSends } from './send';

/** A draft being sent while the server has not answered. */
function inFlight() {
  let answer: (report: SendReport) => void = () => {};
  const engine = fakeEngine({
    'request.send': () => new Promise<SendReport>((done) => (answer = done)),
  });
  const doc = { kind: 'request' as const, ...blankRequest({ url: 'https://a.example' }) };
  fillWorld([{ id: 'draft', open: true, doc }]);
  // While unsaved, history is recorded under the ID of the draft.
  useDocs.setState(({ docs }) => ({
    docs: { ...docs, draft: { ...docs.draft, saved: null } as OpenDoc },
  }));
  const done = sendRequest('draft');
  return { engine, done, answer: (report: SendReport) => answer(report) };
}

it('saving a draft while it is sending moves the send, response and history to the new item', async () => {
  const { engine, done, answer } = inFlight();
  await expect.poll(() => engine.paramsOf('request.send')).toHaveLength(1);
  const { send } = engine.paramsOf('request.send')[0] ?? { send: '' };
  carryReport('draft', 'saved');
  expect(useSends.getState().sending.saved?.send).toBe(send);
  expect(useSends.getState().sending.draft).toBeUndefined();
  expect(tabOfSend(send)).toBe('saved');
  await cancelSend('saved');
  expect(engine.paramsOf('request.cancel')).toEqual([{ send }]);
  answer(sendReport({ id: 'new' }));
  await done;
  expect(useSends.getState().reports.saved?.id).toBe('new');
  expect(useSends.getState().sending).toEqual({});
  expect(engine.paramsOf('history.adopt')).toEqual([{ from: 'draft', to: 'saved' }]);
});

it('does not move history when nothing was saved in between', async () => {
  const { engine, done, answer } = inFlight();
  await expect.poll(() => engine.paramsOf('request.send')).toHaveLength(1);
  answer(sendReport({ id: 'new' }));
  await done;
  expect(useSends.getState().reports.draft?.id).toBe('new');
  expect(engine.paramsOf('history.adopt')).toEqual([]);
});
