import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it } from 'vitest';
import { DialogHost } from '@/ui/dialogs';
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
