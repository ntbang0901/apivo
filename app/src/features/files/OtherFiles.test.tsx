import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import { useFilePlace } from '@/features/parts/openFile';
import { DialogHost } from '@/ui/dialogs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { chooseFile } from './OtherFiles';

it('typing a new name and Enter creates the file and opens it for editing', async () => {
  const engine = fakeEngine({
    'file.list': () => ['.gitignore'],
    'file.create': ({ path }) => ({ path }),
  });
  fillWorld([]);
  render(<DialogHost />);
  void chooseFile();
  await screen.findByRole('button', { name: '.gitignore' });
  await userEvent.keyboard('khách.csv{Enter}');
  expect(engine.paramsOf('file.create')).toEqual([{ path: 'khách.csv' }]);
  await expect.poll(() => useFilePlace.getState().path).toBe('khách.csv');
});
