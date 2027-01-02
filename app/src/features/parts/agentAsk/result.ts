import type { SendReport } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { followFile } from '@/state/docs';
import { showSection } from '@/state/sections';
import { retestRequest, showReport, useSends } from '@/state/send';
import { activeItem, openItem } from '@/state/tabs';
import { useTree } from '@/state/tree';
import { toast, toastError } from '@/ui/toast';
import { offerAfter, onTurnEnd } from './after';

/** The response section each action leaves something to see in. `null` is the response itself. */
const SECTION = { success: null, debug: null, visualize: 'visualize', tests: 'tests' } as const;

export type Shown = keyof typeof SECTION;

/**
 * Shows in the response pane what the agent got, or ran a script for. A user who has moved on gets a
 * button under the turn instead.
 */
export function showingResult(kind: Shown, id: string, prompt: string) {
  const since = Date.now();
  const before = useSends.getState().reports[id]?.id;
  // The sends of an agent do not go through the window, so anything sending here is the user's.
  let hasSent = false;
  const stop = useSends.subscribe(({ sending }) => {
    hasSent ||= id in sending;
  });
  return onTurnEnd(prompt, (chat, end) => {
    stop();
    // An empty pane fills itself from history with what the agent sent, which the user did not do.
    const isAsLeft = () => {
      const shown = useSends.getState().reports[id];
      return shown?.id === before || (before === undefined && (shown?.at ?? 0) >= since);
    };
    void finish(kind, id, since, () => !hasSent && isAsLeft(), chat, end);
  });
}

async function finish(
  kind: Shown,
  id: string,
  since: number,
  isAsLeft: () => boolean,
  chat: string,
  end: number,
): Promise<void> {
  const isHere = whileHere();
  const got = await call('agent.lastSend', { item: id }).catch(() => null);
  if (!isHere()) return;
  const sent = got && got.at >= since ? got : null;
  const section = SECTION[kind];
  if (!sent && !(section && useSends.getState().reports[id]?.response)) return;
  const show = () => apply(id, sent, section).catch(cannot);
  if (activeItem() === id && isAsLeft()) return void show();
  offerAfter(chat, end, {
    label: () => t('Show result'),
    run: () => {
      if (!useTree.getState().nodes[id]) {
        toast(t('The request was deleted.'), { kind: 'warn' });
        return;
      }
      openItem(id);
      void show();
    },
  });
}

const cannot = (error: unknown) => toastError(t("Couldn't show the result"), error);

async function apply(
  id: string,
  sent: SendReport | null,
  section: 'visualize' | 'tests' | null,
): Promise<void> {
  if (sent) showReport(id, sent);
  if (!section) return;
  // The script the agent wrote runs on the response here, once the request has been read again.
  await followFile(id);
  if (await retestRequest(id)) showSection('response', id, section);
}
