import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { platform } from '@/platform';
import { blankPart } from '@/state/blank';
import { TooltipProvider } from '@/ui/Tooltip';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../../tests/engine';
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

it('file có sẵn nội dung trong collection thì lưu ra máy được', async () => {
  const engine = fakeEngine({ 'request.saveFile': () => null });
  const pick = vi.spyOn(platform, 'pickSavePath').mockResolvedValue('/tmp/thẻ.png');
  const content = btoa('xin');
  const part = blankPart({ name: 'f', type: 'file', content, fileName: 'anh/thẻ.png' });
  render(
    <TooltipProvider>
      <PartsTable parts={[part]} onChange={vi.fn()} variables={[]} />
      <ToastHost />
    </TooltipProvider>,
  );
  await userEvent.click(screen.getByRole('button', { name: 'Lưu file anh/thẻ.png ra máy' }));
  expect(await screen.findByText('Đã lưu file')).toBeVisible();
  expect(pick).toHaveBeenCalledWith(expect.objectContaining({ name: 'thẻ.png' }));
  expect(engine.paramsOf('request.saveFile')).toEqual([{ path: '/tmp/thẻ.png', content }]);

  // Đóng hộp chọn mà không chọn gì thì thôi.
  pick.mockResolvedValue(null);
  await userEvent.click(screen.getByRole('button', { name: 'Lưu file anh/thẻ.png ra máy' }));
  expect(engine.paramsOf('request.saveFile')).toHaveLength(1);
});
