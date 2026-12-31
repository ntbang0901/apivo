import { create } from 'zustand';
import type { ChatItem, TurnLimits } from '@/engine/api';
import { showArea } from '@/shell/areas';

export interface AgentRequest {
  prompt: string;
  items: ChatItem[];
  /** How far the turn may go. Missing for what the user typed. */
  limits?: TurnLimits;
  /** Called once the message has gone, with the number of the last message before it. */
  onSent?: (chat: string, after: number) => void;
}

/** What the chat panel was last asked to send. */
export const useAskedAgent = create<{ request: AgentRequest | null }>(() => ({ request: null }));

/** Opens the chat panel and sends this to the agent there, with these items attached. */
export function askAgent(request: AgentRequest): void {
  showArea('sidePanel', 'chat');
  useAskedAgent.setState({ request });
}

/** A button under the end of a turn, for what the screen did not jump to on its own. */
export interface TurnOffer {
  label: () => string;
  run: () => void;
}

export const useTurnOffers = create<{ offers: Record<string, TurnOffer> }>(() => ({ offers: {} }));

export const offerKey = (chat: string, seq: number): string => `${chat} ${seq}`;
