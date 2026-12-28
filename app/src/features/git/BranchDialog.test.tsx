import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import { DialogHost } from '@/ui/dialogs';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { chooseBranch } from './BranchDialog';
import { useGit } from './state';

it('gõ đúng tên nhánh rồi Enter thì sang đúng nhánh đó', async () => {
  const branch = (name: string) => ({ name, current: false, remote: false });
  const engine = fakeEngine({
    'git.branches': () => [branch('domain'), branch('main-cu'), branch('main')],
  });
  fillWorld([]);
  useGit.setState({
    problem: { step: 'push', title: 'Chưa đẩy lên được', message: 'chuyện khác', trouble: null },
  });
  render(<DialogHost />);
  chooseBranch();
  await screen.findByText('domain');
  // Lỗi của việc khác không phải chuyện của hộp này.
  expect(screen.queryByText('chuyện khác')).toBeNull();
  await userEvent.keyboard('main{Enter}');
  expect(engine.paramsOf('git.switch')).toEqual([{ name: 'main', create: false }]);
});

it('asks before deleting an unmerged branch, offers the remote one too, and can undo', async () => {
  const engine = fakeEngine({
    'git.branches': () => [{ name: 'fix', current: false, remote: false }],
    'git.branchLoss': () => ({ unmerged: true, unmergedWithRemote: true, upstream: 'origin/fix' }),
    'git.deleteBranch': () => ({ head: 'abc', upstream: 'origin/fix', remoteHead: 'def' }),
  });
  fillWorld([]);
  render(
    <>
      <DialogHost />
      <ToastHost />
    </>,
  );
  chooseBranch();
  await userEvent.click(await screen.findByRole('button', { name: 'Xóa nhánh fix' }));
  const dialog = await screen.findByRole('dialog', { name: 'Xóa nhánh fix?' });
  expect(dialog).toHaveTextContent('chưa gộp vào đâu cả');
  await userEvent.click(screen.getByRole('checkbox', { name: /origin\/fix/ }));
  await userEvent.click(screen.getByRole('button', { name: 'Xóa nhánh' }));
  await userEvent.click(await screen.findByRole('button', { name: 'Hoàn tác' }));
  expect(engine.paramsOf('git.deleteBranch')).toMatchObject([{ name: 'fix', remote: true }]);
  expect(engine.paramsOf('git.restoreBranch')).toMatchObject([
    { name: 'fix', head: 'abc', upstream: 'origin/fix', remoteHead: 'def' },
  ]);
});
