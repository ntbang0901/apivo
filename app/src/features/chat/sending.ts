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

/** What an app button asked, kept with the message put back in the field when nothing could take it. */
const unsent = new Map<string, AgentRequest>();

/** Sends what is written in the composer, with the items it shows. */
export async function say(items: ChatItem[]): Promise<void> {
  const state = useChat.getState();
  const key = keyOf(state);
  const prompt = (state.drafts[key] ?? '').trim();
  if (!prompt) return;
  // Taken out at once: starting an agent is slow, and Enter pressed again would send it twice.
  clearTyped(key);
  // Sent by hand unchanged, it is still the button's message and stays within its limits.
  await deliver({ ...unsent.get(prompt), prompt, items });
}

/**
 * Sends a message to the conversation on screen, starting one first when there is none. It goes back in the
 * field when nothing can take it, to be sent by hand.
 */
export async function deliver(request: AgentRequest): Promise<void> {
  const { prompt, items } = request;
  if (useChat.getState().view?.state.readOnly) startOver();
  const workspace = currentWorkspace();
  const { open } = useChat.getState();
  // Settled now, so going elsewhere while it is checked does not change where it goes.
  const begun = open ? Promise.resolve(open) : start(true);
  const how = await howToSend(prompt);
  const chat = await begun;
  if (how && chat && (await post(workspace, chat, request, how === 'name'))) {
    unsent.delete(prompt);
    return;
  }
  if (request.limits) unsent.set(prompt, request);
  const isShown = currentWorkspace() === workspace && useChat.getState().open === chat;
  giveBack(workspace, open ?? (chat && isShown ? chat : NEW), prompt, items);
}

/** `false` when it did not go. */
async function post(
  workspace: string | null,
  chat: string,
  { prompt: text, items, limits, onSent }: AgentRequest,
  replaceSecrets: boolean,
): Promise<boolean> {
  try {
    const before = onSent ? await callIn(workspace, 'chat.read', { chat }).catch(() => null) : null;
    const params = { chat, text, items, replaceSecrets, ...(limits && { limits }) };
    await callIn(workspace, 'chat.send', params);
    onSent?.(chat, before?.messages.at(-1)?.seq ?? 0);
    void read();
    void readList();
    return true;
  } catch (error) {
    toastError(t("Couldn't send the message"), error);
    return false;
  }
}
