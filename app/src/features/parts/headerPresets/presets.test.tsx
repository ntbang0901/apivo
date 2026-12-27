import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { expect, it } from 'vitest';
import type { Field, HeaderPreset } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { HeadersEditor } from '../HeadersEditor';

const row = (name: string, value: string): Field => ({
  name,
  value,
  description: '',
  enabled: true,
});

function start(presets: HeaderPreset[], rows: Field[]) {
  let kept = presets;
  const table = { rows };
  const engine = fakeEngine({
    'presets.list': () => kept,
    'presets.save': ({ preset }) => {
      kept = [...kept.filter(({ id }) => id !== preset.id), { ...preset, id: preset.id || 'moi' }];
      return kept;
    },
  });
  fillWorld();
  function Table() {
    const [now, setNow] = useState(rows);
    table.rows = now;
    return <HeadersEditor rows={now} onChange={setNow} variables={[]} inherited={[]} />;
  }
  render(
    <>
      <Table />
      <DialogHost />
      <ToastHost />
    </>,
  );
  return { engine, table };
}

it('lưu các header đang có thành mẫu, nhắc khi token ghi thẳng', async () => {
  const rows = [row('Authorization', 'Bearer abc'), row('Accept', 'application/json')];
  const { engine } = start([], rows);
  await userEvent.click(screen.getByRole('button', { name: 'Lưu thành mẫu…' }));
  const dialog = await screen.findByRole('dialog', { name: 'Lưu mẫu header' });
  expect(dialog).toHaveTextContent('“Authorization” đang ghi thẳng giá trị');
  await userEvent.type(
    within(dialog).getByRole('textbox', { name: 'Tên mẫu' }),
    'Đăng nhập{Enter}',
  );
  await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  expect(engine.paramsOf('presets.save')).toEqual([
    { preset: { id: '', name: 'Đăng nhập', headers: rows } },
  ]);
});

it('chèn mẫu thì nói trước header nào đổi, và hoàn tác được', async () => {
  const preset = {
    id: 'a',
    name: 'Kênh web',
    headers: [row('accept', 'text/csv'), row('X-Kênh', 'web')],
  };
  const before = [row('Accept', 'application/json')];
  const { table } = start([preset], before);
  await userEvent.click(screen.getByRole('button', { name: 'Chèn mẫu…' }));
  const list = await screen.findByRole('list', { name: 'Mẫu header' });
  expect(list).toHaveTextContent('Chèn vào sẽ đổi giá trị của Accept');
  await userEvent.click(within(list).getByRole('button', { name: 'Chèn mẫu Kênh web' }));
  await waitFor(() =>
    expect(table.rows).toEqual([row('Accept', 'text/csv'), row('X-Kênh', 'web')]),
  );
  expect(await screen.findByText('thêm X-Kênh; đổi giá trị của Accept')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Hoàn tác' }));
  expect(table.rows).toEqual(before);
});

it('đọc mẫu hỏng thì nói rõ và cho thử lại, không nói là chưa có mẫu', async () => {
  let isLost = true;
  fakeEngine({
    'presets.list': () => {
      if (isLost) throw new Error('mất liên lạc');
      return [];
    },
  });
  fillWorld();
  render(
    <>
      <HeadersEditor rows={[]} onChange={() => {}} variables={[]} inherited={[]} />
      <DialogHost />
    </>,
  );
  await userEvent.click(screen.getByRole('button', { name: 'Chèn mẫu…' }));
  expect(await screen.findByText(/^Chưa đọc được các mẫu/)).toHaveTextContent('Mất liên lạc');
  expect(screen.queryByText(/^Chưa có mẫu nào/)).toBeNull();
  isLost = false;
  await userEvent.click(screen.getByRole('button', { name: 'Thử lại' }));
  expect(await screen.findByText(/^Chưa có mẫu nào/)).toBeVisible();
});
