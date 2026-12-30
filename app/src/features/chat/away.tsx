import type { ChatQuestion } from '@/engine/api';
import { call } from '@/engine/client';
import { useChatAsks } from '@/features/parts/chatAsks';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { OwnQuestion } from './Asking';
import { useChat } from './store';

/** Dialogs standing for questions of conversations nobody is looking at, by question. */
const shown = new Map<string, () => void>();

function ask(chat: string, agent: string, question: ChatQuestion): void {
  const key = `${chat}:${question.id}`;
  if (shown.has(key)) return;
  void openDialog<void>((close) => {
    shown.set(key, close);
    const reply = (option: string | undefined) => {
      void call('chat.answer', { chat, question: question.id, ...(option && { option }) });
      close();
    };
    return (
      // Closing sets it aside: the question stays in the conversation.
      <Dialog
        title={t('{agent} is waiting for your answer', { agent })}
        onClose={close}
        steady
        size="lg"
      >
        <OwnQuestion question={question} agent={agent} reply={reply} />
      </Dialog>
    );
  });
}

function withdraw(chat: string, keep: ChatQuestion[]): void {
  for (const [key, close] of shown) {
    const [of, id] = key.split(':');
    if (of !== chat || keep.some((one) => String(one.id) === id)) continue;
    shown.delete(key);
    close();
  }
}

const nameOf = (agent: string): string =>
  useChat.getState().agents?.find((one) => one.id === agent)?.name ?? agent;

/** Puts the questions of a conversation that is not on screen in dialogs, and takes back the others. */
export async function askAway(chat: string): Promise<void> {
  if (useChatAsks.getState().onScreen === chat) {
    withdraw(chat, []);
    return;
  }
  // Only the state is wanted, not the messages.
  const view = await call('chat.read', { chat, after: Number.MAX_SAFE_INTEGER }).catch(() => null);
  const questions = view?.state.questions ?? [];
  withdraw(chat, questions);
  if (!view || useChatAsks.getState().onScreen === chat) return;
  for (const question of questions) ask(chat, nameOf(view.agent), question);
}

onEngine('chatChanged', ({ chat }) => void askAway(chat));
useChatAsks.subscribe(({ onScreen }, before) => {
  if (onScreen === before.onScreen) return;
  if (before.onScreen) void askAway(before.onScreen);
  if (onScreen) withdraw(onScreen, []);
});
