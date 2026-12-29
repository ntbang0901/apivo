import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import type { ScratchContents } from '@/engine/api';
import { useKnown } from '@/state/workspaces';
import { fakeEngine } from '../../../tests/engine';
import { AbsorbDialog } from './AbsorbDialog';
import * as scratch from './scratch';

const contents: ScratchContents = {
  path: '/nhap',
  collections: 0,
  mocks: 2,
  requests: 0,
  environments: 0,
  datasets: 0,
  headerPresets: 0,
  sends: 0,
  drafts: 0,
  something: true,
};

it('a scratch area with only mocks can still be moved, saying the mocks go with their collection', async () => {
  const known = { id: 'w', path: '/w', name: 'W', archivedAt: null, presence: 'here' };
  useKnown.setState({ list: [known as never] });
  fakeEngine({ 'workspace.scratchContents': () => contents });
  const move = vi.spyOn(scratch, 'absorbScratch').mockResolvedValue();
  render(<AbsorbDialog close={() => {}} />);
  const box = await screen.findByRole('checkbox', { name: 'Collections (0) and mocks (2)' });
  expect(box).toBeChecked();
  expect(screen.getByRole('button', { name: 'Move' })).toBeEnabled();
  await userEvent.click(box);
  expect(screen.getByRole('button', { name: 'Move' })).toBeDisabled();
  await userEvent.click(box);
  await userEvent.click(screen.getByRole('button', { name: 'Move' }));
  expect(move).toHaveBeenCalledWith('/w', expect.objectContaining({ collections: true }));
});
