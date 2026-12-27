import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import { register } from '@/shell/registry';
import { showSection } from '@/state/sections';
import { showReport } from '@/state/send';
import { hop, sendReport } from '../../../tests/report';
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
});

test('gửi hỏng khi đang xem mục khác thì vẫn thấy lý do và đường tới chỗ sửa', async () => {
  const hops = [hop({ response: null })];
  showReport('a', sendReport({ state: 'failed', response: null, error, hops }));
  showSection('response', 'a', 'headers');
  render(<ResponsePane id="a" />);
  expect(screen.getByRole('alert')).toHaveTextContent('Server không nhận kết nối');
  expect(screen.getByText('Request không có header nào')).toBeVisible();

  await userEvent.click(screen.getByRole('button', { name: 'Xem cách sửa' }));
  expect(screen.getByText('phần body')).toBeVisible();
  // Mục body tự nói lý do, không lặp lại.
  expect(screen.queryByRole('alert')).toBeNull();
});
