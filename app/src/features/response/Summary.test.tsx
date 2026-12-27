import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import type { ResponseView } from '@/engine/api';
import { register } from '@/shell/registry';
import { showReport } from '@/state/send';
import { sendReport } from '../../../tests/report';
import { Summary } from './Summary';

test('bấm việc nên làm trong thẻ trạng thái thì thẻ đóng lại', async () => {
  const { response } = sendReport();
  showReport('a', sendReport({ response: { ...(response as ResponseView), status: 404 } }));
  render(<Summary id="a" onNetwork={() => {}} />);
  await userEvent.click(screen.getByRole('button', { name: /404/ }));
  await userEvent.click(await screen.findByRole('button', { name: 'Mở Params' }));
  await expect.poll(() => screen.queryByRole('dialog')).toBeNull();
});

test('tính năng khác góp được mục vào menu của response', async () => {
  const keep = vi.fn();
  showReport('a', sendReport({ id: 'lần 1' }));
  register({
    id: 'thử',
    responseMenus: [
      {
        id: 'giữ',
        order: 10,
        entries: (id, { id: send }) => [{ label: 'Giữ lại', onSelect: () => keep(id, send) }],
      },
      { id: 'trống', order: 20, entries: () => [] },
    ],
  });
  render(<Summary id="a" onNetwork={() => {}} />);

  await userEvent.click(screen.getByRole('button', { name: 'Việc khác với response' }));
  expect(screen.queryByRole('separator')).toBeNull();
  await userEvent.click(await screen.findByRole('menuitem', { name: 'Giữ lại' }));

  expect(keep).toHaveBeenCalledWith('a', 'lần 1');
});

test('cỡ trên hàng là header cộng body nhận về, không phải body đã giải nén', () => {
  const response = { ...(sendReport().response as ResponseView), size: 5000, bodyBytes: 50 };
  showReport('a', sendReport({ response }));
  render(<Summary id="a" onNetwork={() => {}} />);
  expect(screen.getByRole('button', { name: 'Dung lượng: 150 B' })).toBeVisible();
});

test('ví dụ chưa gửi đi đâu thì hiện cỡ của body', () => {
  const response = { ...(sendReport().response as ResponseView), size: 5000, bodyBytes: 0 };
  showReport('a', sendReport({ response, hops: [] }));
  render(<Summary id="a" onNetwork={() => {}} />);
  expect(screen.getByRole('button', { name: 'Dung lượng: 4,88 KB' })).toBeVisible();
});
