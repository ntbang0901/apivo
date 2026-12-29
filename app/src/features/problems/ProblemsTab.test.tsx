import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { Finding } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { ProblemsTab } from './ProblemsTab';
import { useProblems } from './state';

const finding: Finding = {
  path: 'environments/thử 😀.yaml',
  line: 3,
  column: null,
  code: 'unknownKey',
  message: 'khóa “mau” không có trong environments',
  fix: { type: 'dropKey', key: 'mau' },
};

beforeEach(() => useProblems.setState({ list: null, problem: null, checking: false }));

describe('the Problems tab', () => {
  it('after fixing it rechecks and the line is gone', async () => {
    let left = [finding];
    const engine = fakeEngine({
      'problem.list': () => left,
      'problem.fix': () => {
        left = [];
        return null;
      },
    });
    fillWorld([]);
    render(<ProblemsTab />);
    await userEvent.click(await screen.findByRole('button', { name: 'Remove key mau' }));
    expect(engine.paramsOf('problem.fix')).toEqual([{ path: finding.path, fix: finding.fix }]);
    expect(await screen.findByText('No problems found')).toBeVisible();
  });
});
