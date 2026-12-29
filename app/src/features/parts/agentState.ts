import { create } from 'zustand';
import type { AgentActivity, AgentScriptView } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { activeItem, useTabs } from '@/state/tabs';

interface State extends AgentActivity {
  /** Items an agent changed that nobody has opened since. */
  touched: string[];
  /** Scripts an agent wrote that run sealed until reviewed. */
  scripts: AgentScriptView[];
}

const EMPTY: State = { turns: [], working: [], touched: [], scripts: [] };

/** What agents did and are doing in the open workspace. */
export const useAgents = create<State>(() => EMPTY);

export const useAgentsOn = (): boolean =>
  useSettings((settings) => settings.agents?.enabled ?? false);

export const agentsOn = (): boolean => useSettings.getState().agents?.enabled ?? false;

export async function readAgents(): Promise<void> {
  if (!useSession.getState().workspace) return;
  const isHere = whileHere();
  const [activity, touched, scripts] = await Promise.all([
    call('agent.activity'),
    call('agent.touched'),
    call('agent.scripts'),
  ]).catch(() => [null, null, null] as const);
  if (!isHere() || !activity) return;
  useAgents.setState({ ...activity, touched: touched ?? [], scripts: scripts ?? [] });
  seen();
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
