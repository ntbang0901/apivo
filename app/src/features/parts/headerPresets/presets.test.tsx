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

it('saves the current headers as a preset, warning about literal tokens', async () => {
  const rows = [row('Authorization', 'Bearer abc'), row('Accept', 'application/json')];
  const { engine } = start([], rows);
  await userEvent.click(screen.getByRole('button', { name: 'Save as preset…' }));
  const dialog = await screen.findByRole('dialog', { name: 'Save header preset' });
  expect(dialog).toHaveTextContent('“Authorization” has its value written out');
  await userEvent.type(
    within(dialog).getByRole('textbox', { name: 'Preset name' }),
    'Đăng nhập{Enter}',
  );
  await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  expect(engine.paramsOf('presets.save')).toEqual([
    { preset: { id: '', name: 'Đăng nhập', headers: rows } },
  ]);
});

it('inserting a preset says beforehand which headers change, and can be undone', async () => {
  const preset = {
    id: 'a',
    name: 'Kênh web',
    headers: [row('accept', 'text/csv'), row('X-Kênh', 'web')],
  };
  const before = [row('Accept', 'application/json')];
  const { table } = start([preset], before);
  await userEvent.click(screen.getByRole('button', { name: 'Insert preset…' }));
  const list = await screen.findByRole('list', { name: 'Header presets' });
  expect(list).toHaveTextContent('Inserting will change Accept');
  await userEvent.click(within(list).getByRole('button', { name: 'Insert preset Kênh web' }));
  await waitFor(() =>
    expect(table.rows).toEqual([row('Accept', 'text/csv'), row('X-Kênh', 'web')]),
  );
  expect(await screen.findByText('added X-Kênh; changed Accept')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Undo' }));
  expect(table.rows).toEqual(before);
});

it('a failed preset read says so and offers to retry, without claiming there are none', async () => {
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
  await userEvent.click(screen.getByRole('button', { name: 'Insert preset…' }));
  expect(await screen.findByText(/^Couldn't read the presets/)).toHaveTextContent('Mất liên lạc');
  expect(screen.queryByText(/^No presets yet/)).toBeNull();
  isLost = false;
  await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
  expect(await screen.findByText(/^No presets yet/)).toBeVisible();
});
