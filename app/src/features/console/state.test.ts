import { expect, test, vi } from 'vitest';
import type { ConsoleEntry } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { moveTo } from '../../../tests/workspaces';
import { textOf } from './entries';
import { clearConsole, useConsole } from './state';

const printed = (id: number, text: string, masked: string | null = null): ConsoleEntry => ({
  id,
  at: 0,
  send: 'lan-1',
  item: null,
  name: 'Đăng nhập',
  body: { type: 'log', level: 'log', values: [text], masked: masked === null ? null : [masked] },
});
const shown = () => useConsole.getState().entries.map(textOf);

test('a shown line sent again by the app is replaced in place, not added', async () => {
  const engine = fakeEngine();
  engine.emit({ type: 'console', entries: [printed(1, 'một'), printed(2, 'rat-kin')] });
  await vi.waitFor(() => expect(shown()).toEqual(['một', 'rat-kin']));
  engine.emit({ type: 'console', entries: [printed(3, 'rat-kin')] });
  const masked = [printed(2, 'rat-kin', '****'), printed(3, 'rat-kin', '****')];
  engine.emit({ type: 'console', entries: masked });
  await vi.waitFor(() => expect(shown()).toEqual(['một', '****', '****']));
});

test('lines of the previous workspace arriving late are dropped', async () => {
  const answers: ((entries: ConsoleEntry[]) => void)[] = [];
  fakeEngine({ 'console.list': () => new Promise((done) => answers.push(done)) });
  moveTo('a');
  moveTo('b');
  await vi.waitFor(() => expect(answers).toHaveLength(2));
  answers[1]?.([printed(2, 'của b')]);
  await vi.waitFor(() => expect(shown()).toEqual(['của b']));
  answers[0]?.([printed(1, 'của a')]);
  await new Promise((done) => setTimeout(done));
  expect(shown()).toEqual(['của b']);
});

test('heavy lines push the oldest out early, and the newest always stays', async () => {
  const engine = fakeEngine({ 'console.clear': () => null });
  await clearConsole();
  const heavy = 'ạ'.repeat(1024 * 1024);
  for (let id = 1; id <= 40; id++) {
    engine.emit({ type: 'console', entries: [printed(id, heavy)] });
  }
  await vi.waitFor(() => expect(useConsole.getState().entries.at(-1)?.id).toBe(40));
  const { entries } = useConsole.getState();
  expect(entries.length).toBeLessThan(25);
  expect(entries.length).toBeGreaterThan(5);

  engine.emit({ type: 'console', entries: [printed(41, heavy.repeat(60))] });
  await vi.waitFor(() => expect(useConsole.getState().entries.map(({ id }) => id)).toEqual([41]));
});

test('dropping old lines leaves a mark to report it, and clearing the console removes it', async () => {
  const engine = fakeEngine({ 'console.clear': () => null });
  await clearConsole();
  engine.emit({ type: 'console', entries: [printed(1, 'một')] });
  await vi.waitFor(() => expect(shown()).toEqual(['một']));
  expect(useConsole.getState().isCut).toBe(false);
  const many = Array.from({ length: 5000 }, (_, at) => printed(at + 2, `line ${at}`));
  engine.emit({ type: 'console', entries: many });
  await vi.waitFor(() => expect(useConsole.getState().entries).toHaveLength(5000));
  expect(useConsole.getState().isCut).toBe(true);
  await clearConsole();
  expect(useConsole.getState().isCut).toBe(false);
});
