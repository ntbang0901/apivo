import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { CommandLineInfo } from '@/engine/api';
import { ToastHost } from '@/ui/toast';
import { fakeEngine } from '../../../../tests/engine';
import { fillWorld } from '../../../../tests/world';
import { useCommandLine } from '../commandLine';
import { AgentsPage } from './AgentsPage';

const PROGRAM = '/Applications/apivo.app/Contents/MacOS/apivo-cli';
const FIX = 'echo fix >> ~/.zshrc';

const info = (change: Partial<CommandLineInfo> = {}): CommandLineInfo => ({
  state: 'ready',
  path: '/nha/.local/bin/apivo',
  target: null,
  reachable: true,
  fix: null,
  ...change,
});

const world = (first: CommandLineInfo, installed = info()) =>
  fakeEngine({
    'agent.status': () => ({ supported: true, program: PROGRAM }),
    'agent.connections': () => [],
    'agent.reaches': () => [],
    'commandLine.info': () => first,
    'commandLine.install': () => installed,
  });

const show = () =>
  render(
    <>
      <AgentsPage />
      <ToastHost />
    </>,
  );

beforeEach(() => {
  useCommandLine.setState(useCommandLine.getInitialState(), true);
  fillWorld();
});

test('the full path gives way to the short name once the command is installed', async () => {
  world(info({ state: 'absent' }));
  show();
  expect(
    await screen.findByText(`claude mcp add --scope user apivo -- ${PROGRAM} mcp`),
  ).toBeVisible();
  await userEvent.click(await screen.findByRole('button', { name: 'Install' }));
  expect(await screen.findByText('claude mcp add --scope user apivo -- apivo mcp')).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Install' })).toBeNull();
});

test('installed where the terminal does not look, it says how to fix that and keeps the full path', async () => {
  world(info({ state: 'absent' }), info({ reachable: false, fix: FIX }));
  show();
  await userEvent.click(await screen.findByRole('button', { name: 'Install' }));
  expect(await screen.findByText(FIX)).toBeVisible();
  expect(screen.queryByRole('button', { name: 'Install' })).toBeNull();
  expect(screen.getByText(`claude mcp add --scope user apivo -- ${PROGRAM} mcp`)).toBeVisible();
});
