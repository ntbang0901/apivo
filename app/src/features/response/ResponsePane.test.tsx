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

test('gửi hỏng khi đang xem mục khác thì vẫn thấy lý do và đường tới chỗ sửa', async () => {
  const hops = [hop({ response: null })];
  showReport('a', sendReport({ state: 'failed', response: null, error, hops }));
  showSection('response', 'a', 'headers');
  render(<ResponsePane id="a" />);
  expect(screen.getByRole('alert')).toHaveTextContent('Server không nhận kết nối');
  expect(screen.getByText('The request has no headers')).toBeVisible();

  await userEvent.click(screen.getByRole('button', { name: 'See how to fix it' }));
  expect(screen.getByText('phần body')).toBeVisible();
  // Mục body tự nói lý do, không lặp lại.
  expect(screen.queryByRole('alert')).toBeNull();
});

test('xóa response rồi hoàn tác thì kết quả về lại', async () => {
  showReport('b', sendReport({ id: 'lần 2' }));
  clearResponse('b', sendReport({ id: 'lần 2' }));
  expect(useSends.getState().reports.b).toBeUndefined();
  await undoLast();
  expect(useSends.getState().reports.b?.id).toBe('lần 2');
});

test('vừa xóa response thì lần gửi trước không hiện lại ngay, có kết quả mới rồi mới thôi', () => {
  const report = sendReport({ id: 'lần 3' });
  showReport('c', report);
  render(<ResponsePane id="c" />);
  act(() => clearResponse('c', report));
  expect(screen.queryByText('the previous send')).toBeNull();
  act(() => showReport('c', sendReport({ id: 'lần 4' })));
  act(() => clearReport('c'));
  expect(screen.getByText('the previous send')).toBeVisible();
});

test('chưa biết có lần gửi trước hay không thì chưa hiện gợi ý', () => {
  const { rerender } = render(<ResponsePane id="chưa biết" />);
  expect(screen.queryByText('gợi ý')).toBeNull();
  rerender(<ResponsePane id="mới" />);
  expect(screen.getByText('gợi ý')).toBeVisible();
});
