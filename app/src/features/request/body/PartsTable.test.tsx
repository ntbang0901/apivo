import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { blankPart } from '@/state/blank';
import { TooltipProvider } from '@/ui/Tooltip';
import { PartsTable } from './PartsTable';

it('file có sẵn nội dung trong collection thì hiện tên và dung lượng, bỏ đi được', async () => {
  const part = blankPart({ name: 'f', type: 'file', content: btoa('xin'), fileName: 'x.txt' });
  const onChange = vi.fn();
  render(
    <TooltipProvider>
      <PartsTable parts={[part]} onChange={onChange} variables={[]} />
    </TooltipProvider>,
  );
  expect(screen.getByText('x.txt')).toBeVisible();
  expect(screen.getByText('3 B')).toBeVisible();
  expect(screen.queryByText('Chưa chọn file')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Bỏ file x.txt' }));
  expect(onChange).toHaveBeenLastCalledWith([{ ...part, content: '' }]);
});
