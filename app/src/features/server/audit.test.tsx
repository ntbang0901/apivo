import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import type { AuditLine } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { Audit } from './Audit';
import type { AuditLines } from './AuditLines';
import { sentenceOf } from './auditWords';

// Rows are drawn for what fits on screen, and nothing has a size here.
vi.mock('./AuditLines', () => ({
  AuditLines: ({ lines, names }: Parameters<typeof AuditLines>[0]) =>
    lines.map((line) => <p key={line.seq}>{sentenceOf(line, names)}</p>),
}));

const line: AuditLine = {
  seq: 1,
  at: 0,
  actor: 'an',
  team: null,
  credential: null,
  actorName: 'An',
  ip: '127.0.0.1',
  act: 'member.add',
  place: 'account:linh',
  allowed: true,
  times: 1,
  detail: { role: 'developer' },
};

it('learns who the lines are about once the server is back', async () => {
  let away = true;
  const orAway = <T,>(answer: T) => {
    if (away) throw new Error('could not reach the server');
    return answer;
  };
  const person = { id: 'linh', name: 'Linh' } as never;
  fakeEngine({
    'remote.audit': () => orAway({ lines: [line], next: null }),
    'remote.members': () => orAway({ people: [person], canAdd: [] }),
    'remote.services': () => orAway([]),
    'remote.workspaces': () => orAway([]),
  });
  fillWorld([]);
  render(<Audit server="s" />);
  const again = await screen.findByRole('button', { name: 'Try again' });
  away = false;
  await userEvent.click(again);
  expect(await screen.findByText('An: Added a member — Linh · Developer')).toBeVisible();
});
