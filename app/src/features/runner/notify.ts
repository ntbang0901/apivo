import { whileHere } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { platform } from '@/platform';
import { onEngine } from '@/state/events';
import { useTabs } from '@/state/tabs';
import { namedOr } from '@/ui/ItemName';
import { toast } from '@/ui/toast';
import { whenStarted } from './start';
import { isShowing, showRun } from './tab';
import { badOf, stateWords } from './words';

/** Notifies when a run finishes while the user is looking elsewhere. */
onEngine('runEnded', async ({ entry }) => {
  // A user who stopped it already knows. Scheduled monitors have their own notices.
  if (entry.state === 'stopped' || entry.monitor) return;
  const isHere = whileHere();
  await whenStarted();
  if (!isHere()) return;
  const { active } = useTabs.getState();
  const isWatching = active !== null && isShowing(active, entry.id);
  const { label } = stateWords(entry);
  const { done, planned } = entry.counts;
  const isGood = entry.state === 'completed' && badOf(entry.counts) === 0;
  const title = t('“{name}” finished', { name: namedOr(entry.name) });
  const detail = t('{state}, {done}/{total} requests ran', {
    state: label,
    done: formatNumber(done),
    total: formatNumber(planned),
  });
  if (!document.hasFocus()) void platform.notify(title, detail).catch(() => {});
  if (isWatching) return;
  toast(title, {
    kind: isGood ? 'ok' : 'warn',
    description: detail,
    action: { label: t('View'), run: () => showRun(entry.id) },
  });
});
