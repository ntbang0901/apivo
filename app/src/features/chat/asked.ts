import type { AgentRequest } from '@/features/parts/askAgent';
import { howToSend } from './secretQuestion';
import { attach, keyOf, post, setDraft, start, startOver, useChat } from './store';

/**
 * Sends what another part of the app asked, beside whatever the user was typing. It is left in the field
 * when nothing can take it now, to be sent by hand.
 */
export async function deliver({ prompt, items }: AgentRequest): Promise<void> {
  if (useChat.getState().view?.state.readOnly) startOver();
  const how = await howToSend(prompt);
  if (how) {
    const chat = await start();
    if (chat && (await post(chat, prompt, items, how === 'name'))) return;
  }
  const state = useChat.getState();
  setDraft([state.drafts[keyOf(state)], prompt].filter(Boolean).join('\n'));
  for (const item of items) attach(item);
}
