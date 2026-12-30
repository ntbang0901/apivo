import { expect, it } from 'vitest';
import type { AuditLine } from '@/engine/api';
import { sentenceOf } from './auditWords';

const line = (more: Partial<AuditLine>): AuditLine => ({
  seq: 1,
  at: 0,
  team: 't',
  actor: 'a',
  actorName: 'An',
  credential: null,
  ip: '10.0.0.1',
  act: 'login',
  place: 'account:a',
  allowed: true,
  times: 1,
  detail: null,
  ...more,
});
const names = new Map([['w', 'Payments']]);

it('never says someone signed in when they were refused', () => {
  expect(sentenceOf(line({}), names)).toBe('An: Signed in');
  const refused = { allowed: false, place: '', times: 4 };
  expect(sentenceOf(line(refused), names)).toBe('An: Was refused a sign-in (4 times)');
  // A name nobody has comes from outside, not from the server.
  const nobody = { ...refused, actor: null, actorName: null, times: 1 };
  expect(sentenceOf(line(nobody), names)).toBe('Someone: Was refused a sign-in');
  const machine = { actor: null, actorName: null, ip: null, act: 'server.setup' };
  expect(sentenceOf(line(machine), names)).toBe('Server machine: Set up the server');
});

it('points out a workspace opened by someone who could not open it', () => {
  const given = { act: 'workspace.member', place: 'workspace:w' };
  const detail = { name: 'Linh', role: 'viewer' };
  const plain = 'An: Changed workspace access — Payments · Linh · Viewer';
  expect(sentenceOf(line({ ...given, detail: { ...detail, takeover: false } }), names)).toBe(plain);
  expect(sentenceOf(line({ ...given, detail: { ...detail, takeover: true } }), names)).toBe(
    `${plain} (a workspace they couldn't open)`,
  );
});
