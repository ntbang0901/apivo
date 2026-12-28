import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it, vi } from 'vitest';
import type { PartDoc } from '@/engine/api';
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
  expect(screen.queryByText('No file chosen')).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Remove file x.txt' }));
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
  await userEvent.click(
    screen.getByRole('button', { name: 'Save file anh/thẻ.png to this machine' }),
  );
  expect(await screen.findByText('File saved')).toBeVisible();
  expect(pick).toHaveBeenCalledWith(expect.objectContaining({ name: 'thẻ.png' }));
  expect(engine.paramsOf('request.saveFile')).toEqual([{ path: '/tmp/thẻ.png', content }]);

  // Đóng hộp chọn mà không chọn gì thì thôi.
  pick.mockResolvedValue(null);
  await userEvent.click(
    screen.getByRole('button', { name: 'Save file anh/thẻ.png to this machine' }),
  );
  expect(engine.paramsOf('request.saveFile')).toHaveLength(1);
});

it('dán nhiều cặp vào ô tên thành nhiều dòng, khối JSON thì giữ nguyên chỗ xuống dòng', async () => {
  fakeEngine({ 'variables.dynamic': () => [] });
  let parts: PartDoc[] = [];
  function Form() {
    const [now, setNow] = useState([blankPart()]);
    parts = now;
    return <PartsTable parts={now} onChange={setNow} variables={[]} />;
  }
  render(
    <TooltipProvider>
      <Form />
    </TooltipProvider>,
  );
  const name = (row: number) => screen.getByRole('combobox', { name: `Name, row ${row}` });
  await userEvent.click(name(1));
  await userEvent.paste('tên: Số đỏ\ngiá: 45000');
  // Dòng trống đang đứng được thế chỗ, không nằm lại thành một dòng rỗng.
  expect(parts).toEqual([
    blankPart({ name: 'tên', value: 'Số đỏ' }),
    blankPart({ name: 'giá', value: '45000' }),
  ]);
  await userEvent.click(name(3));
  await userEvent.paste('{\n  "a": 1\n}');
  expect(parts[2]?.name).toBe('{\n  "a": 1\n}');
});
