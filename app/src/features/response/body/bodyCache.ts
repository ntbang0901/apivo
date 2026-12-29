/**
 * Bodies already read, so reopening a pane has its text at once. A pane being shown holds its own body, so
 * dropping one here never takes text off the screen.
 */
import { reportKey, useSends } from '@/state/send';
import { onSlack } from '@/state/slack';
import { allTabs, useTabs } from '@/state/tabs';
import type { Body } from './useBody';

const KEPT = 40;
/**
 * Characters. Text with accents costs two bytes a character, and the text pane keeps one more string per
 * line.
 */
const KEPT_LENGTH = 16 * 1024 * 1024;

const cache = new Map<string, Body>();

export const cachedBody = (key: string): Body | undefined => cache.get(key);

export function rememberBody(key: string, body: Body): void {
  cache.delete(key);
  // The read can finish after the tab was closed or sent again, and then nothing would ever drop it.
  if (!isWanted(body.wanted.view.id)) return;
  cache.set(key, body);
  let total = 0;
  for (const { text } of cache.values()) total += text.length;
  // The one just read is last, so it stays even when it alone is over the limit.
  for (const [oldest, { text }] of cache) {
    if (cache.size <= 1 || (cache.size <= KEPT && total <= KEPT_LENGTH)) break;
    cache.delete(oldest);
    total -= text.length;
  }
}

export const dropBodies = (): void => cache.clear();

/**
 * While idle only this many characters are kept. Reading an ordinary body again leaves its pane blank for a
 * moment.
 */
const IDLE_LENGTH = 4 * 1024 * 1024;

onSlack(() => {
  let left = IDLE_LENGTH;
  for (const [key, { text }] of [...cache].reverse()) {
    if (text.length > left) cache.delete(key);
    else left -= text.length;
  }
});

/** The response was read before it is shown, and a tab is about to show it. */
const expected = new Map<string, string>();

export const expectBody = (report: string, tab: string): void => {
  expected.set(report, tab);
};

/** A tab is showing this response, or is about to once its send finishes. */
function isWanted(report: string): boolean {
  const { reports, sending } = useSends.getState();
  const next = expected.get(report);
  return allTabs()
    .map(reportKey)
    .some((key) => reports[key]?.id === report || (key === next && key in sending));
}

function release(): void {
  const { sending } = useSends.getState();
  for (const [report, tab] of expected) if (!(tab in sending)) expected.delete(report);
  for (const [key, body] of cache) if (!isWanted(body.wanted.view.id)) cache.delete(key);
}

useSends.subscribe(({ reports, sending }, before) => {
  if (reports !== before.reports || sending !== before.sending) release();
});

useTabs.subscribe(({ model }, before) => {
  if (model !== before.model) release();
});
