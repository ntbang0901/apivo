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

it('a file whose content is in the collection shows its name and size, and can be removed', async () => {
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

it('a file whose content is in the collection can be saved to the machine', async () => {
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

  // Closing the picker without choosing does nothing.
  pick.mockResolvedValue(null);
  await userEvent.click(
    screen.getByRole('button', { name: 'Save file anh/thẻ.png to this machine' }),
  );
  expect(engine.paramsOf('request.saveFile')).toHaveLength(1);
});

it('pasting several pairs into a name makes several rows, a JSON block keeps its line breaks', async () => {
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
  // The blank row being used is replaced, not left behind as an empty one.
  expect(parts).toEqual([
    blankPart({ name: 'tên', value: 'Số đỏ' }),
    blankPart({ name: 'giá', value: '45000' }),
  ]);
  await userEvent.click(name(3));
  await userEvent.paste('{\n  "a": 1\n}');
  expect(parts[2]?.name).toBe('{\n  "a": 1\n}');
});
