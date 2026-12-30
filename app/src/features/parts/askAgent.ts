import { create } from 'zustand';
import type { ChatItem } from '@/engine/api';
import { showArea } from '@/shell/areas';

export interface AgentRequest {
  prompt: string;
  items: ChatItem[];
}

/** What the chat panel was last asked to send. */
export const useAskedAgent = create<{ request: AgentRequest | null }>(() => ({ request: null }));

/** Opens the chat panel and sends this to the agent there, with these items attached. */
export function askAgent(request: AgentRequest): void {
  showArea('sidePanel', 'chat');
  useAskedAgent.setState({ request });
}
