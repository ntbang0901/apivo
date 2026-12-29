import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { CheckDoc, ExampleDoc } from '@/engine/api';
import { blankCheck, checksFromResponse, jsonCheck } from '@/features/parts/checks';
import { undoLast } from '@/features/parts/undo';
import { blankRequest } from '@/state/blank';
import { docOf, editDoc } from '@/state/docs';
import { useSends } from '@/state/send';
import { type FakeEngine, fakeEngine } from '../../../tests/engine';
import { sendReport } from '../../../tests/report';
import { moveTo } from '../../../tests/workspaces';
import { fillWorld, type Item } from '../../../tests/world';
import { RequestChecks } from './ChecksSection';
import { toScript } from './ToScript';

const status = blankCheck();
const same = blankCheck({ check: 'example', path: 'Đủ', is: 'matches', value: '' });
const price = jsonCheck('$.gia', 'equals', '1');

const saved = (name: string): ExampleDoc => ({
  id: name,
  name,
  request: null,
  response: {
    status: 200,
    reason: 'OK',
    headers: [],
    body: 'x'.repeat(5000),
    base64: false,
    cut: false,
    language: 'json',
  },
  baseline: false,
  rules: { ignored: [], anyOrder: false, key: '', keyOrder: false },
});

const request = (id: string, checks: CheckDoc[]): Item => ({
  id,
  doc: {
    kind: 'request',
    ...blankRequest({ name: 'View' }),
    checks,
    examples: [saved('Đủ'), saved('Khác')],
  },
  open: true,
});

const rowsOf = (id: string): CheckDoc[] => {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'request' ? doc.checks : [];
};

let engine: FakeEngine;
beforeEach(() => {
  engine = fakeEngine({
    'check.describe': ({ rows }) =>
      rows.map((_, at) => ({ title: `dòng ${at}`, problem: null, key: String(at) })),
    'check.script': () => 'pm.test("x", () => {});',
    'check.fromResponse': () => [price],
  });
  fillWorld([request('xem', [status, same, price])]);
  useSends.setState({ reports: { xem: sendReport() } });
});

test('asks about the rows without sending example bodies', async () => {
  render(<RequestChecks id="xem" />);
  await screen.findByRole('button', { name: 'Delete row 3' });
  const [asked] = engine.paramsOf('check.describe');
  expect(asked?.examples.map(({ name, response }) => [name, response.body])).toEqual([['Đủ', '']]);
});

test("removing a row moves focus to the next row's delete button, or the add button after the last", async () => {
  render(<RequestChecks id="xem" />);
  await userEvent.click(await screen.findByRole('button', { name: 'Delete row 2' }));
  expect(screen.getByRole('button', { name: 'Delete row 2' })).toHaveFocus();
  await userEvent.keyboard('{Enter}');
  expect(screen.getByRole('button', { name: 'Delete row 1' })).toHaveFocus();
  await userEvent.keyboard('{Enter}');
  expect(rowsOf('xem')).toEqual([]);
  expect(screen.getByRole('button', { name: 'Add a check' })).toHaveFocus();
});

test('undoing a move to script puts the rows back where they were', async () => {
  await toScript('xem', [1]);
  expect(rowsOf('xem')).toEqual([status, price]);
  await undoLast();
  expect(rowsOf('xem')).toEqual([status, same, price]);

  // If the table was edited since, those edits stay and the old rows go last.
  await toScript('xem', [0]);
  editDoc<'request'>('xem', ({ checks }) => ({ checks: checks.slice(1) }));
  await undoLast();
  expect(rowsOf('xem')).toEqual([price, status]);
});

test('after switching workspaces nothing is written into the request with the same ID there', async () => {
  const made = checksFromResponse('xem');
  const moved = toScript('xem', [0]);
  moveTo('khac', [request('xem', [status])]);
  await Promise.all([made, moved]);
  expect(rowsOf('xem')).toEqual([status]);
});
