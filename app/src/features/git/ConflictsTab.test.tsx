import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import type { GitStatus } from '@/engine/api';
import { useTyping } from '@/features/parts/typeInTerminal';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { ConflictsTab } from './ConflictsTab';

const status: GitStatus = {
  state: 'ready',
  branch: 'main',
  head: 'abc1234',
  upstream: null,
  ahead: 0,
  behind: 0,
  operation: 'merge',
  changes: [],
  outside: 1,
  stagedOutside: 0,
  conflictsOutside: 1,
  remotes: [],
};

it('with conflicts left outside the workspace it does not claim everything is resolved', async () => {
  let now = status;
  fakeEngine({ 'git.status': () => now, 'git.conflicts': () => [] });
  fillWorld([]);
  render(<ConflictsTab />);
  expect(await screen.findByText('1 conflicted file outside the workspace')).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Finish merge' })).toBeNull();
  await userEvent.click(screen.getByRole('button', { name: 'Show in the terminal' }));
  expect(useTyping.getState().command).toBe('git status');

  now = { ...status, conflictsOutside: 0 };
  await userEvent.click(screen.getByRole('button', { name: 'Reload' }));
  expect(await screen.findByRole('button', { name: 'Finish merge' })).toBeEnabled();
});
