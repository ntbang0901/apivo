import { render, screen, within } from '@testing-library/react';
import { expect, it } from 'vitest';
import type { ScratchContents } from '@/engine/api';
import { useScratch } from '@/state/scratch';
import { useKnown } from '@/state/workspaces';
import { fakeEngine } from '../../tests/engine';
import { Welcome } from './Welcome';

const contents = (change: Partial<ScratchContents>): ScratchContents => ({
  path: '/nhap',
  collections: 0,
  mocks: 0,
  requests: 0,
  environments: 0,
  datasets: 0,
  headerPresets: 0,
  sends: 0,
  drafts: 0,
  something: false,
  ...change,
});

it('with no workspace but things left in the scratch area, the way back comes before other paths', async () => {
  useKnown.setState({ list: [] });
  useScratch.setState({ contents: null });
  fakeEngine({
    'workspace.scratchContents': () => contents({ requests: 2, something: true }),
  });
  render(<Welcome />);
  const back = await screen.findByRole('button', { name: /^Scratch space/ });
  expect(within(back).getByText('2 requests')).toBeVisible();
  const create = screen.getByRole('button', { name: 'Create workspace' });
  expect(back.compareDocumentPosition(create)).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
});

it('with an empty scratch area the welcome screen does not mention it', async () => {
  useKnown.setState({ list: [] });
  useScratch.setState({ contents: null });
  const engine = fakeEngine({ 'workspace.scratchContents': () => contents({}) });
  render(<Welcome />);
  await expect.poll(() => engine.paramsOf('workspace.scratchContents')).toHaveLength(1);
  expect(screen.queryByRole('button', { name: /^Scratch space/ })).toBeNull();
});
