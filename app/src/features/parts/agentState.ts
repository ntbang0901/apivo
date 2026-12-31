import { create } from 'zustand';
import type { AgentActivity, AgentScriptView } from '@/engine/api';
import { call, errorMessage, whileHere } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { activeItem, useTabs } from '@/state/tabs';

interface State extends AgentActivity {
  /** Items an agent changed that nobody has opened since. */
  touched: string[];
  /** Scripts an agent wrote that run sealed until reviewed. */
  scripts: AgentScriptView[];
  /** `false` until the first answer, so an empty list is not mistaken for nothing done. */
  isRead: boolean;
  /** Why the last read failed. */
  problem: string | null;
}

const EMPTY: State = {
  turns: [],
  working: [],
  touched: [],
  scripts: [],
  isRead: false,
  problem: null,
};

/** What agents did and are doing in the open workspace. */
export const useAgents = create<State>(() => EMPTY);

export const useAgentsOn = (): boolean =>
  useSettings((settings) => settings.agents?.enabled ?? false);

export const agentsOn = (): boolean => useSettings.getState().agents?.enabled ?? false;

/** Whether the buttons that start an agent on something are shown. */
export const useAiShown = (): boolean =>
  useSettings(
    (settings) => (settings.agents?.enabled ?? false) && (settings.agents?.quickActions ?? true),
  );

export const aiShown = (): boolean => {
  const { agents } = useSettings.getState();
  return (agents?.enabled ?? false) && (agents?.quickActions ?? true);
};

let latest = 0;

/**
 * Every call of an agent announces itself twice, so reads overlap. Only the last one asked for counts: an
 * older answer landing after it would leave a finished call showing as running.
 */
export async function readAgents(): Promise<void> {
  if (!useSession.getState().workspace) return;
  const isHere = whileHere();
  latest += 1;
  const mine = latest;
  const isLatest = () => isHere() && mine === latest;
  try {
    const [activity, touched, scripts] = await Promise.all([
      call('agent.activity'),
      call('agent.touched'),
      call('agent.scripts'),
    ]);
    if (!isLatest() || !activity) return;
    useAgents.setState({
      ...activity,
      touched: touched ?? [],
      scripts: scripts ?? [],
      isRead: true,
      problem: null,
    });
    seen();
  } catch (error) {
    if (isLatest()) useAgents.setState({ problem: errorMessage(error) });
  }
}

/** Opening an item is how its mark goes away. */
function seen(): void {
  const id = activeItem();
  if (id && useAgents.getState().touched.includes(id)) {
    useAgents.setState(({ touched }) => ({ touched: touched.filter((one) => one !== id) }));
    void call('agent.seen', { id }).catch(() => {});
  }
}

onEngine('agentChanged', () => void readAgents());
onEngine('resync', () => void readAgents());
// A script edited by hand or reviewed elsewhere changes which ones are sealed.
onEngine('itemsChanged', () => {
  if (useAgents.getState().scripts.length) void readAgents();
});
useTabs.subscribe(seen);
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  useAgents.setState(EMPTY);
  void readAgents();
});
