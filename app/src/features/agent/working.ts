import { create } from 'zustand';
import type { AgentWorking } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { BEFORE } from '@/ui/delay';
import { toastError } from '@/ui/toast';
import { useAgents } from '../parts/agentState';

/** An agent makes one call right after another. Clearing the line in between would make it blink. */
const LINGER = 600;

/**
 * One call per agent, the one waiting for the user first. Calls too short to read about are left out.
 * Kept once for the whole app, so the status bar and the panel never disagree.
 */
export const useWorking = create<AgentWorking[]>(() => []);

export function onePerAgent(working: AgentWorking[]): AgentWorking[] {
  const waitingFirst = working.toSorted((a, b) => Number(b.waiting) - Number(a.waiting));
  const sessions = waitingFirst.map((one) => one.session);
  return waitingFirst.filter((one, at) => sessions.indexOf(one.session) === at);
}

let timer: ReturnType<typeof setTimeout> | undefined;

function show(): void {
  timer = undefined;
  useWorking.setState(onePerAgent(useAgents.getState().working), true);
}

function follow(): void {
  const { working, isRead } = useAgents.getState();
  const isBusy = working.length > 0;
  const shown = useWorking.getState();
  const isShown = shown.length > 0;
  // Once answered, nobody waits for the user any more, so that line does not linger.
  const isOver = !isBusy && shown.some((one) => one.waiting);
  if (isBusy !== isShown && isRead && !isOver) {
    timer ??= setTimeout(show, isBusy ? BEFORE : LINGER);
    return;
  }
  clearTimeout(timer);
  // Another workspace was opened, or the calls themselves changed.
  if (isShown) show();
  else timer = undefined;
}

follow();
useAgents.subscribe(follow);

export const stopAgents = (session?: string): void =>
  void call('agent.stop', session ? { session } : {}).catch((error) =>
    toastError(t("Couldn't stop the agent"), error),
  );
