import { expect, it, vi } from 'vitest';
import type { SendReport } from '@/engine/api';
import { blankRequest } from '@/state/blank';
import { fakeEngine } from '../../tests/engine';
import { sendReport } from '../../tests/report';
import { fillWorld } from '../../tests/world';
import { onAnswer, sendRequest, useSends } from './send';

const work = vi.fn<(id: string, report: SendReport) => Promise<unknown>>();
onAnswer((id, report) => work(id, report));

const start = () => {
  fakeEngine({ 'request.send': () => sendReport({ id: 'mới' }) });
  const doc = { kind: 'request' as const, ...blankRequest({ url: 'https://a.example' }) };
  fillWorld([{ id: 'a', open: true, doc }]);
  useSends.setState({ reports: { a: sendReport({ id: 'cũ' }) } });
};
const shown = () => useSends.getState().reports.a?.id;

it('kết quả cũ ở lại tới khi phần cần đọc trước đã xong', async () => {
  start();
  let done = () => {};
  work.mockImplementation(() => new Promise<void>((resolve) => (done = resolve)));
  const sending = sendRequest('a');
  await expect.poll(() => work.mock.calls.length).toBe(1);
  expect(shown()).toBe('cũ');
  done();
  await sending;
  expect(shown()).toBe('mới');
});

it('đọc trước quá lâu hay bị hỏng thì kết quả vẫn hiện', async () => {
  for (const slow of [() => new Promise(() => {}), () => Promise.reject(new Error('đứt'))]) {
    start();
    work.mockImplementation(slow);
    await sendRequest('a');
    expect(shown()).toBe('mới');
  }
});
