import { expect, it } from 'vitest';
import type { EnvironmentDoc, LocalValue, VariableDoc } from '@/engine/api';
import { blankEnvironment } from '@/state/blank';
import { compareRows, withValue } from './rows';

const variable = (name: string, change: Partial<VariableDoc> = {}): VariableDoc => ({
  name,
  value: `giá trị ${name}`,
  description: '',
  secret: false,
  enabled: true,
  ...change,
});
const environment = (
  variables: VariableDoc[],
  change: Partial<EnvironmentDoc> = {},
): EnvironmentDoc => ({ ...blankEnvironment('Máy tôi'), variables, ...change });

const none = () => [];
const local = (name: string, change: Partial<LocalValue> = {}): LocalValue => ({
  name,
  value: 'máy này',
  secret: false,
  removed: false,
  ...change,
});

const docs = {
  thử: environment([variable('host'), variable('mã 🚚'), variable('')]),
  chung: environment([variable('token', { secret: true, value: null })]),
  thật: environment(
    [variable('host', { value: 'sai' }), variable('host'), variable('mã 🚚', { enabled: false })],
    { extends: 'chung' },
  ),
};

it('what each environment has, where it comes from and what is missing', () => {
  const rows = compareRows(['thử', 'thật'], docs, none, ['mới']);
  expect(rows.map(({ name }) => name)).toEqual(['host', 'mã 🚚', 'mới']);
  const [host, code] = rows;
  expect(host).toMatchObject({ isMissing: false, secret: false });
  expect(host?.cells[1]).toMatchObject({ state: 'own', row: { value: 'giá trị host' } });
  expect(code?.cells.map(({ state }) => state)).toEqual(['own', 'off']);
  expect(code?.isMissing).toBe(true);
  expect(rows[2]?.cells.map(({ state }) => state)).toEqual(['missing', 'missing']);
});

it('a variable taken from another environment is not missing, and a secret is secret in every column', () => {
  const [, , token] = compareRows(['thử', 'chung', 'thật'], docs, none);
  expect(token).toMatchObject({ name: 'token', secret: true, isMissing: true });
  expect(token?.cells).toMatchObject([
    { state: 'missing' },
    { state: 'own' },
    { state: 'inherited', from: 'chung' },
  ]);
});

it('variables only on this machine still show, and this machine is not counted as missing them', () => {
  const locals: Record<string, LocalValue[]> = {
    thử: [local('riêng'), local('đã xóa', { value: null, removed: true })],
    chung: [local('riêng', { value: null, secret: true })],
  };
  const rows = compareRows(['thử', 'chung', 'thật'], docs, (id) => locals[id] ?? []);
  expect(rows.map(({ name }) => name)).not.toContain('đã xóa');
  expect(rows.find(({ name }) => name === 'riêng')).toMatchObject({
    secret: true,
    isMissing: false,
    cells: [
      { state: 'local', row: { value: 'máy này' } },
      { state: 'local' },
      { state: 'inherited', from: 'chung' },
    ],
  });
});

it('two environments taking variables from each other do not hang the app', () => {
  const loop = { a: environment([], { extends: 'b' }), b: environment([], { extends: 'a' }) };
  expect(compareRows(['a', 'b'], loop, none, ['x'])).toHaveLength(1);
});

it('setting a value: edits the row in use, turns on an off row, or adds a row', () => {
  expect(withValue(docs.thật, 'host', 'mới').variables.map(({ value }) => value)).toEqual([
    'sai',
    'mới',
    'giá trị mã 🚚',
  ]);
  expect(withValue(docs.thật, 'mã 🚚', '1').variables[2]).toMatchObject({
    value: '1',
    enabled: true,
  });
  expect(withValue(docs.thử, 'cổng', '80').variables.at(-1)).toMatchObject({ name: 'cổng' });
  const port = environment([variable('cổng', { value: 80 })]);
  expect(withValue(port, 'cổng', '8080').variables[0]?.value).toBe(8080);
});
