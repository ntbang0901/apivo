import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { EngineError } from '@/engine/client';
import { register } from '@/shell/registry';
import { showReport, showReportOf } from '@/state/send';
import { useSettings } from '@/state/settings';
import { openNewRequest } from '@/state/tabs';
import { fakeEngine } from '../../../../tests/engine';
import { sendReport } from '../../../../tests/report';
import { ResponsePane } from '../ResponsePane';
import { BodySection } from './BodySection';

register({
  id: 'thử',
  responseSections: [
    { id: 'body', order: 10, title: () => 'Body', component: BodySection },
    { id: 'vẽ', order: 15, title: () => 'Trang vẽ', under: 'body', component: () => 'trang đã vẽ' },
  ],
});

useSettings.setState({
  editor: { useTabs: false, indent: 4, wordWrap: false },
  response: { jsonFirst: false },
} as never);

const JSON_INFO = {
  kind: 'json',
  detected: 'json',
  charset: 'UTF-8',
  problem: null,
  parts: 0,
  length: 9,
  results: null,
} as never;

const blank = () => {
  const report = sendReport();
  return { ...report, response: report.response && { ...report.response, size: 0 } };
};

test('a response with no body can still open a script-built page', async () => {
  showReport('a', blank());
  render(<ResponsePane id="a" />);
  expect(screen.getByText('The response has no body')).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Trang vẽ' }));
  expect(screen.getByText('trang đã vẽ')).toBeVisible();
  await userEvent.click(screen.getByRole('button', { name: 'Body' }));
  expect(screen.getByText('The response has no body')).toBeVisible();
});

test('in collection run results that page is its own section, so there is no button doing nothing', () => {
  fakeEngine({});
  showReportOf('run 1', 'a', blank());
  render(<BodySection id="run 1" />);
  expect(screen.getByText('The response has no body')).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Trang vẽ' })).toBeNull();
});

test('the preview button shows only once it is known whether there is a Table button, so it is not pushed away under the mouse', async () => {
  let answer = (_: unknown) => {};
  const checked = new Promise((resolve) => {
    answer = resolve;
  });
  const { paramsOf } = fakeEngine({
    'response.view': () => JSON_INFO,
    'response.table': () => checked as never,
  });
  showReport('c', sendReport());
  const { unmount } = render(<ResponsePane id="c" />);
  await waitFor(() => expect(paramsOf('response.table')).toHaveLength(1));
  expect(screen.queryByRole('button', { name: 'Trang vẽ' })).toBeNull();

  answer({ columns: ['mã'], rows: 1, found: 1, page: [] });
  const table = await screen.findByRole('button', { name: 'Table' });
  const drawn = screen.getByRole('button', { name: 'Trang vẽ' });
  expect(table.compareDocumentPosition(drawn)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);

  // Coming back to the tab it is already known, and both buttons are in place from the start.
  unmount();
  render(<ResponsePane id="c" />);
  expect(screen.getByRole('button', { name: 'Table' })).toBeVisible();
  expect(screen.getByRole('button', { name: 'Trang vẽ' })).toBeVisible();
});

test('when it cannot be known whether there is a table, the preview button still shows', async () => {
  fakeEngine({
    'response.view': () => JSON_INFO,
    'response.table': () => {
      throw new Error('mất liên lạc');
    },
  });
  showReport('d', sendReport({ id: 'lần khác' }));
  render(<ResponsePane id="d" />);
  expect(await screen.findByRole('button', { name: 'Trang vẽ' })).toBeVisible();
});

test('a response the engine has let go of offers to send again, not a pointless retry', async () => {
  const gone = { code: 'notFound', message: 'response này không còn', detail: null } as const;
  const { paramsOf } = fakeEngine({
    'response.view': () => {
      throw new EngineError(gone);
    },
  });
  const id = openNewRequest({ url: 'http://a.test' });
  showReport(id, sendReport({ id: 'đã bỏ' }));
  const { unmount } = render(<ResponsePane id={id} />);
  expect(await screen.findByText(/^This content is no longer in the app/)).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Try again' })).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Send again' }));
  await waitFor(() => expect(paramsOf('request.send')).toHaveLength(1));
  unmount();

  showReportOf('run 2', id, sendReport({ id: 'đã bỏ của lần chạy' }));
  render(<BodySection id="run 2" />);
  expect(await screen.findByText(/^This content is no longer in the app/)).toBeVisible();
  expect(screen.queryByRole('button', { name: /again/i })).toBeNull();
});
