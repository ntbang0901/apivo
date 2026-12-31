import type { ChatItem } from '@/engine/api';
import { whileHere } from '@/engine/client';
import { askAgent } from '@/features/parts/askAgent';
import { saveFirst } from '@/features/parts/saveFirst';
import { t } from '@/i18n';
import { save } from '@/shell/saving';
import { docOf } from '@/state/docs';
import { isDraft, shownName } from '@/state/drafts';
import { useSends } from '@/state/send';
import { offerAfter, onTurnEnd } from './after';
import * as ask from './prompts';
import { type Shown, showingResult } from './result';

/** The agent reads files, so what it is asked about has to be in one. */
async function savedId(id: string): Promise<string | null> {
  const open = docOf(id);
  if (!open) return null;
  if (isDraft(open)) return save(id);
  return (await saveFirst([id], t('The agent reads the saved request.'))) ? id : null;
}

/** The request and, when history kept it, the send on screen. */
function attached(id: string, name: string): ChatItem[] {
  const request: ChatItem = { kind: 'request', id, name };
  const report = useSends.getState().reports[id];
  if (!report?.history) return [request];
  const doc = docOf(id)?.doc;
  const method = doc && 'method' in doc ? doc.method : '';
  const label = [method, name, report.response?.status].filter(Boolean).join(' ');
  return [request, { kind: 'send', id: `send:${report.history}`, name: label }];
}

async function aboutRequest(
  id: string,
  words: (name: string, id: string) => ask.Ask,
  shows: Shown | null,
): Promise<void> {
  const isHere = whileHere();
  const saved = await savedId(id);
  if (!saved || !isHere()) return;
  const open = docOf(saved);
  if (!open) return;
  const name = shownName(open);
  const { prompt, limits } = words(name, saved);
  askAgent({
    prompt,
    limits,
    items: attached(saved, name),
    ...(shows && { onSent: showingResult(shows, saved, prompt) }),
  });
}

export const getSuccess = (id: string) => aboutRequest(id, ask.success, 'success');
export const visualizeResponse = (id: string) => aboutRequest(id, ask.visualize, 'visualize');
export const writeTests = (id: string) => aboutRequest(id, ask.tests, 'tests');
export const debugRequest = (id: string) => aboutRequest(id, ask.debug, 'debug');
export const exploreApi = (id: string) => aboutRequest(id, ask.explore, null);

export const askFailedTests = (id: string, failed: string[]) =>
  aboutRequest(id, (name, saved) => ask.failedTests(name, saved, failed), 'tests');

export function askRunRow(run: number, runName: string, row: number, name: string): void {
  const items: ChatItem[] = [{ kind: 'run', id: `run:${run}`, name: runName }];
  askAgent({ ...ask.runFailure(run, row, name), items });
}

export function askRun(run: number, runName: string): void {
  const items: ChatItem[] = [{ kind: 'run', id: `run:${run}`, name: runName }];
  askAgent({ ...ask.runFailures(run), items });
}

/** `back` returns to the choice, which stays the user's to make. */
export function askConflict(question: string, name: string, back: () => void): void {
  const asked = ask.conflict(question, name);
  const items: ChatItem[] = [{ kind: 'conflict', id: `conflict:${question}`, name }];
  const offer = { label: () => t('Back to the conflict'), run: back };
  askAgent({
    ...asked,
    items,
    onSent: onTurnEnd(asked.prompt, (chat, end) => offerAfter(chat, end, offer)),
  });
}

export interface Decision {
  collection: ChatItem;
  comparison: string;
  change: number;
  name: string;
}

export function askDecision({ collection, comparison, change, name }: Decision, back: () => void) {
  const asked = ask.decision(collection.id, comparison, change, name);
  const offer = { label: () => t('Back to the differences'), run: back };
  askAgent({
    ...asked,
    items: [collection],
    onSent: onTurnEnd(asked.prompt, (chat, end) => offerAfter(chat, end, offer)),
  });
}
