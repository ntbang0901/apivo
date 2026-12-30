import type { ChatItem } from '@/engine/api';
import { callIn, currentWorkspace } from '@/engine/client';
import type { AgentRequest } from '@/features/parts/askAgent';
import { t } from '@/i18n';
import { toastError } from '@/ui/toast';
import { howToSend } from './secretQuestion';
import {
  clearTyped,
  giveBack,
  keyOf,
  NEW,
  read,
  readList,
  start,
  startOver,
  useChat,
} from './store';

/** Sends what is written in the composer, with the items it shows. */
export async function say(items: ChatItem[]): Promise<void> {
  const state = useChat.getState();
  const key = keyOf(state);
  const prompt = (state.drafts[key] ?? '').trim();
  if (!prompt) return;
  // Taken out at once: starting an agent is slow, and Enter pressed again would send it twice.
  clearTyped(key);
  await deliver({ prompt, items });
}

/**
 * Sends a message to the conversation on screen, starting one first when there is none. It goes back in the
 * field when nothing can take it, to be sent by hand.
 */
export async function deliver({ prompt, items }: AgentRequest): Promise<void> {
  if (useChat.getState().view?.state.readOnly) startOver();
  const workspace = currentWorkspace();
  const { open } = useChat.getState();
  // Settled now, so going elsewhere while it is checked does not change where it goes.
  const begun = open ? Promise.resolve(open) : start(true);
  const how = await howToSend(prompt);
  const chat = await begun;
  if (how && chat && (await post(workspace, chat, prompt, items, how === 'name'))) return;
  const isShown = currentWorkspace() === workspace && useChat.getState().open === chat;
  giveBack(workspace, open ?? (chat && isShown ? chat : NEW), prompt, items);
}

/** `false` when it did not go. */
async function post(
  workspace: string | null,
  chat: string,
  text: string,
  items: ChatItem[],
  replaceSecrets: boolean,
): Promise<boolean> {
  try {
    await callIn(workspace, 'chat.send', { chat, text, items, replaceSecrets });
    void read();
    void readList();
    return true;
  } catch (error) {
    toastError(t("Couldn't send the message"), error);
    return false;
  }
}
