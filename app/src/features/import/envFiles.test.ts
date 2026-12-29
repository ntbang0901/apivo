import { expect, test, vi } from 'vitest';
import type { WatchedEnvFile } from '@/engine/api';
import { fakeEngine } from '../../../tests/engine';
import { moveTo } from '../../../tests/workspaces';
import { useEnvFiles } from './envFiles';

const watched = (path: string): WatchedEnvFile =>
  ({ environment: 'dev', path, state: 'same' }) as never;
const shown = () => useEnvFiles.getState().files.map(({ path }) => path);

test("the previous workspace's list arriving late is dropped", async () => {
  const answers: ((files: WatchedEnvFile[]) => void)[] = [];
  fakeEngine({ 'envFile.list': () => new Promise((done) => answers.push(done)) });
  moveTo('a');
  moveTo('b');
  await vi.waitFor(() => expect(answers).toHaveLength(2));
  answers[1]?.([watched('/b/.env')]);
  await vi.waitFor(() => expect(shown()).toEqual(['/b/.env']));
  answers[0]?.([watched('/a/.env')]);
  await new Promise((done) => setTimeout(done));
  expect(shown()).toEqual(['/b/.env']);
});
