import { create } from 'zustand';
import type { Outgoing, SendReport, SentRequest } from '@/engine/api';
import { call, errorMessage, whileHere } from '@/engine/client';
import { t } from '@/i18n';
import { openDoc } from '@/state/docs';
import { type Asking, newAsking, passGates } from '@/state/gates';
import { composed, showReport } from '@/state/send';
import { useSession } from '@/state/session';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { trials } from '@/state/trials';
import { activeEnvironment } from '@/state/variables';
import { toast, toastError } from '@/ui/toast';
import { isSaved, tabFor } from './open';
import { setOwner } from './owners';
import { holdsNow, view } from './viewing';

interface Resending {
  done: number;
  total: number;
  /** Name of the send in flight, to cancel exactly this one. */
  send: string;
}

/** Sends being resent one by one. */
export const useResending = create<{ now: Resending | null }>(() => ({ now: null }));

let isStopped = false;

export async function stopResending(): Promise<void> {
  isStopped = true;
  const { now } = useResending.getState();
  if (!now) return;
  await call('request.cancel', { send: now.send }).catch((error) =>
    toastError(t("Couldn't stop the run"), error),
  );
}

function outgoingFor({ entry: { item }, doc, parent }: SentRequest): Outgoing {
  const environment = activeEnvironment();
  return {
    doc: { kind: 'request', ...doc },
    ...(isSaved(item) ? { item } : item ? { draft: item } : {}),
    ...(nodeOf(parent) && parent ? { parent } : {}),
    ...(environment ? { environment } : {}),
    ...(Object.keys(trials()).length ? { trials: trials() } : {}),
  };
}

async function sendAgain(
  sent: SentRequest,
  { done, total, asking }: { done: number; total: number; asking: Asking },
): Promise<SendReport | null> {
  if (!sent.exact) {
    throw new Error(
      t(
        "Passwords typed directly in the request can't be read back. Open the request, fill them in, then send.",
      ),
    );
  }
  const outgoing = outgoingFor(sent);
  const passed = await passGates({ send: outgoing }, asking);
  const request = passed && composed({ ...outgoing, ...passed });
  if (!request) return null;
  const send = crypto.randomUUID();
  useResending.setState({ now: { done, total, send } });
  return call('request.send', { send, request });
}

/** Resends the exact old content, oldest first, with the currently selected environment. */
export async function resend(ids: number[]): Promise<void> {
  if (useResending.getState().now || !ids.length) return;
  isStopped = false;
  const isHere = whileHere();
  const total = ids.length;
  let answered = 0;
  let sent = 0;
  let problem: string | null = null;
  const asking = newAsking();
  try {
    for (const [index, id] of ids.toSorted((a, b) => a - b).entries()) {
      if (isStopped) break;
      try {
        const request = await call('history.request', { id });
        const report = await sendAgain(request, { done: index, total, asking });
        // If the user changes their mind when asked, the rest stop too.
        if (!report) break;
        sent++;
        if (report.response) answered++;
        if (total === 1 && isHere()) await showResult(request, report);
      } catch (error) {
        if (total === 1) toastError(t("Couldn't send again"), error);
        problem ??= errorMessage(error);
      }
    }
  } finally {
    useResending.setState({ now: null });
  }
  if (total > 1) announce({ total, sent, answered, problem });
}

/** Resending one, the user wants to see its response at once. */
async function showResult(sent: SentRequest, report: SendReport): Promise<void> {
  const isHere = whileHere();
  const { item } = sent.entry;
  if (isSaved(item)) await openDoc(item);
  if (!isHere()) return;
  const id = isSaved(item) ? item : tabFor(sent);
  if (item && item !== id) setOwner(report.id, item);
  if (holdsNow(id, sent.doc)) showReport(id, report);
  else view(id, { request: sent, bodySaved: true, report }, true);
  openItem(id, { preview: true });
}

interface Outcome {
  total: number;
  sent: number;
  answered: number;
  problem: string | null;
}

function announce({ total, sent, answered, problem }: Outcome): void {
  const title =
    sent === total
      ? t('Sent {count} {count:request|requests} again', { count: total })
      : t('Sent {sent} of {total} requests again', { sent, total });
  const silent = sent - answered;
  toast(title, {
    kind: problem ? 'error' : silent ? 'warn' : 'ok',
    description:
      problem ??
      (silent ? t('{count} {count:send|sends} got no response', { count: silent }) : undefined),
  });
}

// The remaining sends belong to the workspace just left.
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id !== before.workspace?.id) isStopped = true;
});
