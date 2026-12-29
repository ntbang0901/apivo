import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { register } from '@/shell/registry';
import { showSection } from '@/state/sections';
import { clearReport, showReport, useSends } from '@/state/send';
import { hop, sendReport } from '../../../tests/report';
import { undoLast } from '../parts/undo';
import { clearResponse } from './clear';
import { ResponsePane } from './ResponsePane';
import { HeadersSection } from './sections/HeadersSection';

const error = {
  kind: 'connect' as const,
  code: 'ECONNREFUSED',
  message: 'server không nhận kết nối',
  hint: null,
  barred: null,
  keystore: null,
};

register({
  id: 'thử',
  responseSections: [
    { id: 'body', order: 10, title: () => 'Body', component: () => 'phần body' },
    { id: 'headers', order: 20, title: () => 'Headers', component: HeadersSection },
  ],
  responsePlaceholders: [
    {
      id: 'last',
      order: 10,
      useShown: (id) => (id === 'chưa biết' ? null : id !== 'mới'),
      component: () => 'the previous send',
    },
  ],
  emptyResponses: [{ id: 'gợi ý', order: 10, component: () => 'gợi ý' }],
});

test('a failed send while viewing another section still shows why and the way to fix it', async () => {
  const hops = [hop({ response: null })];
  showReport('a', sendReport({ state: 'failed', response: null, error, hops }));
  showSection('response', 'a', 'headers');
  render(<ResponsePane id="a" />);
  expect(screen.getByRole('alert')).toHaveTextContent('Server không nhận kết nối');
  expect(screen.getByText('The request has no headers')).toBeVisible();

  await userEvent.click(screen.getByRole('button', { name: 'See how to fix it' }));
  expect(screen.getByText('phần body')).toBeVisible();
  // The body section states the reason itself, without repeating.
  expect(screen.queryByRole('alert')).toBeNull();
});

test('clearing the response then undoing brings the result back', async () => {
  showReport('b', sendReport({ id: 'lần 2' }));
  clearResponse('b', sendReport({ id: 'lần 2' }));
  expect(useSends.getState().reports.b).toBeUndefined();
  await undoLast();
  expect(useSends.getState().reports.b?.id).toBe('lần 2');
});

test('right after clearing, the previous send does not reappear until there is a new result', () => {
  const report = sendReport({ id: 'lần 3' });
  showReport('c', report);
  render(<ResponsePane id="c" />);
  act(() => clearResponse('c', report));
  expect(screen.queryByText('the previous send')).toBeNull();
  act(() => showReport('c', sendReport({ id: 'lần 4' })));
  act(() => clearReport('c'));
  expect(screen.getByText('the previous send')).toBeVisible();
});

test('until it knows whether there was a previous send, it shows no suggestion', () => {
  const { rerender } = render(<ResponsePane id="chưa biết" />);
  expect(screen.queryByText('gợi ý')).toBeNull();
  rerender(<ResponsePane id="mới" />);
  expect(screen.getByText('gợi ý')).toBeVisible();
});
