import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import type { AuditLine } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { Audit } from './Audit';
import type { AuditLines } from './AuditLines';
import { onTop } from './auditLog';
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

it('keeps the lines on screen until those of another filter are here', async () => {
  let answer = (_: { lines: AuditLine[]; next: null }) => {};
  let refuse = (_: Error) => {};
  fakeEngine({
    'remote.audit': ({ filter }) =>
      filter?.act
        ? new Promise((done, fail) => {
            answer = done;
            refuse = fail;
          })
        : { lines: [line], next: null },
    'remote.members': () => ({ people: [], canAdd: [] }),
    'remote.services': () => [],
    'remote.workspaces': () => [],
  });
  fillWorld([]);
  render(<Audit server="s" />);
  const choose = async (name: string) => {
    await userEvent.click(screen.getByRole('combobox', { name: 'Action' }));
    await userEvent.click(await screen.findByRole('option', { name }));
  };
  const before = await screen.findByText('An: Added a member — Developer');
  await choose('Signed in');
  expect(before).toBeVisible();
  await act(async () =>
    answer({ lines: [{ ...line, seq: 2, act: 'login', place: '' }], next: null }),
  );
  expect(screen.getByText('An: Signed in')).toBeVisible();
  expect(before).not.toBeInTheDocument();

  // Without an answer the lines of the filter before would pass for one.
  await choose('Changed a role');
  await act(async () => refuse(new Error('could not reach the server')));
  expect(screen.getByRole('alert')).toBeVisible();
  expect(screen.queryByText('An: Signed in')).not.toBeInTheDocument();
});

it('reading again keeps the older pages already read', () => {
  const page = (seqs: number[], next: number | null) => ({
    key: 'a',
    lines: seqs.map((seq) => ({ ...line, seq })),
    next,
  });
  const seqs = (read: ReturnType<typeof onTop>) => read.lines.map(({ seq }) => seq);
  const joined = onTop(page([6, 5, 4, 3], 3), page([8, 7, 6], 6));
  expect([seqs(joined), joined.next]).toEqual([[8, 7, 6, 5, 4, 3], 3]);
  // More happened than fits a page: what lies between is not known, so the old ones go.
  const apart = onTop(page([6, 5], 5), page([10, 9, 8], 8));
  expect([seqs(apart), apart.next]).toEqual([[10, 9, 8], 8]);
});
