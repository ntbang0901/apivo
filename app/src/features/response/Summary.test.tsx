import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test, vi } from 'vitest';
import { register } from '@/shell/registry';
import { showReport } from '@/state/send';
import { sendReport } from '../../../tests/report';
import { Summary } from './Summary';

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
