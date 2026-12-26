import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { ScanCommit, ScanMode } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { commitCheck, useCommitScan } from './commit';

const found = (mode: ScanMode): ScanCommit => ({
  mode,
  names: { r: 'Sách' },
  findings: [
    {
      item: 'r',
      pointer: '/headers/0/value',
      from: 0,
      to: 10,
      rule: 'github-pat',
      label: 'GitHub token',
      confidence: 'high',
      masked: 'ghp_••••••2X',
      field: 'Authorization',
    },
  ],
});

beforeEach(() => {
  useCommitScan.setState({ result: null, seen: '' });
  fillWorld([]);
});

test('lần đầu dừng lại cho xem, bấm lần nữa mới commit; việc máy tự làm thì luôn dừng', async () => {
  fakeEngine({ 'scan.commit': () => found('auto') });
  expect(await commitCheck.allows(['r'], true)).toBe(false);
  expect(await commitCheck.allows(['r'])).toBe(false);
  expect(await commitCheck.allows(['r'])).toBe(true);
  expect(await commitCheck.allows(['r'], true)).toBe(false);
});

test('ở mức chặn thì không bao giờ commit, và khung Git cho cất ngay', async () => {
  const engine = fakeEngine({
    'scan.commit': () => found('block'),
    'scan.move': () => ({
      moved: [{ name: 'github_pat', places: 1 }],
      items: [],
      left: [],
      undo: '1',
    }),
  });
  expect(await commitCheck.allows(['r'])).toBe(false);
  expect(await commitCheck.allows(['r'])).toBe(false);
  const Check = commitCheck.component;
  if (!Check) throw new Error('thiếu khung');
  render(<Check keys={['r']} reads={1} />);
  expect(await screen.findByText('Header Authorization trong “Sách”')).toBeInTheDocument();
  expect(screen.getByText('Chưa commit được vì còn bí mật viết thẳng')).toBeInTheDocument();
  await userEvent.click(screen.getByRole('button', { name: 'Cất vào biến bí mật' }));
  expect(engine.paramsOf('scan.move')).toEqual([
    {
      drafts: [],
      places: [{ item: 'r', pointer: '/headers/0/value', from: 0 }],
      target: { kind: 'variable' },
    },
  ]);
});
