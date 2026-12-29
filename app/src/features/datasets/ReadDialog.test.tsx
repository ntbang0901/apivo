import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, test } from 'vitest';
import type { DatasetLook, SourceDoc } from '@/engine/api';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { editReading } from './ReadDialog';

const source: SourceDoc = {
  id: 's1',
  name: 'bang',
  kind: 'file',
  path: 'datasets/files/bang.xlsx',
  sheet: 'Cũ',
};

const look: DatasetLook = {
  kind: 'sheet',
  options: { sheet: 'Mới' },
  sheets: ['Mới'],
  columns: [{ name: 'ten', kind: 'text' }],
  rows: [['Lan']],
  ragged: 0,
  size: 100,
};

test('when the saved sheet is gone another sheet can still be picked', async () => {
  fakeEngine({
    'dataset.look': ({ options }) => {
      if (options?.sheet === 'Cũ') throw new Error('file không có sheet "Cũ"');
      return look;
    },
  });
  render(<DialogHost onBroken={() => {}} />);
  void editReading('d1', source);

  expect(await screen.findByRole('combobox', { name: 'Sheet' })).toBeInTheDocument();
  expect(screen.getByText(/ile không có sheet "Cũ"/)).toBeInTheDocument();
  expect(screen.getByRole('button', { name: 'Save' })).toBeDisabled();
});

test('a type forced under the former name of an unnamed column shows and can be changed', async () => {
  const saved: unknown[] = [];
  fakeEngine({
    'dataset.look': ({ options }) => {
      saved.push(options?.columns);
      return { ...look, columns: [{ name: 'column_2', kind: 'text' }] };
    },
  });
  render(<DialogHost onBroken={() => {}} />);
  void editReading('d1', { ...source, sheet: 'Mới', columns: { cột_2: 'text' } });

  const type = await screen.findByRole('combobox', { name: 'Type of column column_2' });
  await userEvent.click(type);
  const text = await screen.findByRole('option', { name: 'text' });
  expect(text).toHaveAttribute('aria-selected', 'true');
  await userEvent.click(screen.getByRole('option', { name: 'number' }));
  await waitFor(() => expect(saved.at(-1)).toEqual({ column_2: 'number' }));
});
