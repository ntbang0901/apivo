import { render, screen } from '@testing-library/react';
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
