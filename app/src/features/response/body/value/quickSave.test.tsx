import { act, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it } from 'vitest';
import type { LocalValue, VisibleVariable } from '@/engine/api';
import { undoLast } from '@/features/parts/undo';
import { blankEnvironment } from '@/state/blank';
import { chooseEnvironment } from '@/state/variables';
import { DialogHost } from '@/ui/dialogs';
import { type FakeEngine, fakeEngine } from '../../../../../tests/engine';
import { moveTo } from '../../../../../tests/workspaces';
import { fillWorld } from '../../../../../tests/world';
import type { Body } from '../useBody';
import { keepInto } from './quickSave';
import { ValueFoot } from './ValueFoot';

const variable = (name: string, extra: Partial<VisibleVariable> = {}): VisibleVariable => ({
  name,
  value: 'cũ',
  secret: false,
  origin: 'environment',
  scope: 'env',
  scopeName: 'Máy tôi',
  shadowed: false,
  empty: false,
  fromVault: null,
  ...extra,
});

let engine: FakeEngine;

function setUp(value: string, variables: VisibleVariable[], local: LocalValue[] = []) {
  engine = fakeEngine({
    'variables.visible': () => variables,
    'variables.local': () => local,
    'variables.reveal': () => 'bí mật cũ',
    'response.at': () => ({ path: ['title'] }) as never,
    'response.value': () => JSON.stringify(value) as never,
    'item.read': () => ({ doc: blankEnvironment('Máy tôi'), revision: '1' }) as never,
  });
  const body = { wanted: { view: {}, xpath: null } } as unknown as Body;
  render(
    <>
      <ValueFoot id="a" body={body} place={{ line: 1, column: 1 }} menu={() => []} lines={9} />
      <DialogHost />
    </>,
  );
}

const save = () => userEvent.click(screen.getByRole('button', { name: 'Save to variable' }));
const pick = async (name: string) => userEvent.click(await screen.findByRole('menuitem', { name }));

afterEach(async () => {
  // Dialogs opened with `openDialog` remain between tests.
  for (const close of screen.queryAllByRole('button', { name: 'Cancel' })) {
    await userEvent.click(close);
  }
});

beforeEach(() => {
  fillWorld([{ id: 'env', doc: { kind: 'environment', ...blankEnvironment('Máy tôi') } }]);
  chooseEnvironment('env');
});

it('without an environment it opens a dialog asking name and place', async () => {
  chooseEnvironment(null);
  setUp('abc', []);
  await save();
  expect(await screen.findByRole('dialog', { name: 'Save to variable' })).toBeVisible();
});

it("choosing an environment variable saves at once, and undo returns to the file's value", async () => {
  setUp('Mắt biếc 🌿', [variable('tựa'), variable('khác', { origin: 'globals', scope: 'g' })]);
  await screen.findByRole('button', { name: 'Save to variable', expanded: false });
  await save();
  expect(screen.queryByRole('menuitem', { name: 'khác' })).toBeNull();
  await pick('tựa');
  await expect
    .poll(() => engine.paramsOf('variables.keep'))
    .toEqual([{ scope: 'env', name: 'tựa', value: 'Mắt biếc 🌿', secret: false }]);
  await act(undoLast);
  expect(engine.paramsOf('variables.forget')).toEqual([{ scope: 'env', name: 'tựa' }]);
});

it('for a variable with an own or secret value, undo returns exactly that value', async () => {
  const own = { name: 'khóa', value: null, secret: true, removed: false };
  setUp('mã mới', [variable('khóa', { secret: true, value: null })], [own]);
  await screen.findByRole('button', { name: 'Save to variable', expanded: false });
  await save();
  await pick('khóa');
  await expect.poll(() => engine.paramsOf('variables.keep')).toHaveLength(1);
  await act(undoLast);
  expect(engine.paramsOf('variables.set')).toEqual([
    { scope: 'env', name: 'khóa', value: 'bí mật cũ', secret: true },
  ]);
});

it('a secret-looking value for a variable not marked secret is asked in a dialog', async () => {
  setUp('abc', [variable('access_token')]);
  await screen.findByRole('button', { name: 'Save to variable', expanded: false });
  await save();
  await pick('access_token');
  const dialog = await screen.findByRole('dialog', { name: 'Save to variable' });
  expect(dialog).toHaveTextContent('••••••••');
  expect(engine.paramsOf('variables.keep')).toEqual([]);
});

it('switching workspaces midway writes nothing and leaves no undo there', async () => {
  let leave: 'variables.local' | 'variables.keep' = 'variables.local';
  const leaving = (method: typeof leave) => method === leave && moveTo('khác');
  engine = fakeEngine({
    'variables.local': () => {
      leaving('variables.local');
      return [];
    },
    'variables.keep': () => {
      leaving('variables.keep');
      return null;
    },
    'item.read': () => ({ doc: blankEnvironment('Máy tôi'), revision: '1' }) as never,
  });
  await act(() => keepInto('a', variable('tựa'), 'mới'));
  expect(engine.paramsOf('variables.keep')).toEqual([]);

  leave = 'variables.keep';
  moveTo('w');
  await act(() => keepInto('a', variable('tựa'), 'mới'));
  expect(engine.paramsOf('variables.keep')).toHaveLength(1);
  await act(undoLast);
  expect(engine.paramsOf('variables.forget')).toEqual([]);
});
