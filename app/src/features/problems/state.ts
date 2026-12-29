import { create } from 'zustand';
import type { Finding, Fix } from '@/engine/api';
import { call, errorMessage, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';
import { toastError } from '@/ui/toast';

export const useProblems = create<{
  /** `null` until the first check finishes. */
  list: Finding[] | null;
  problem: string | null;
  checking: boolean;
}>(() => ({ list: null, problem: null, checking: false }));

let turn = 0;

export async function checkAll(): Promise<void> {
  if (useSession.getState().phase !== 'open') return;
  const mine = ++turn;
  const here = whileHere();
  useProblems.setState({ checking: true });
  try {
    const list = await call('problem.list');
    if (here() && mine === turn) useProblems.setState({ list, problem: null, checking: false });
  } catch (error) {
    if (here() && mine === turn) {
      useProblems.setState({ problem: errorMessage(error), checking: false });
    }
  }
}

export async function applyFix(path: string, fix: Fix): Promise<void> {
  try {
    await call('problem.fix', { path, fix });
  } catch (error) {
    toastError(t('Could not fix it'), error);
  }
  await checkAll();
}

/** Checking the whole folder costs more than reading one file, so it waits a bit longer. */
const SETTLE = 1500;
let timer: ReturnType<typeof setTimeout> | undefined;

function checkSoon(): void {
  clearTimeout(timer);
  timer = setTimeout(() => void checkAll(), SETTLE);
}

let watching = false;

export function watchProblems(): void {
  if (watching) return;
  watching = true;
  onEngine('itemsChanged', checkSoon);
  onEngine('workspaceChanged', checkSoon);
  useSession.subscribe(({ workspace, phase }, before) => {
    const moved = workspace?.id !== before.workspace?.id;
    if (moved) useProblems.setState({ list: null, problem: null, checking: false });
    if (phase === 'open' && (moved || before.phase !== 'open')) checkSoon();
  });
  if (useSession.getState().phase === 'open') checkSoon();
}
