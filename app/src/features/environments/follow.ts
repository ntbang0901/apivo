import { t } from '@/i18n';
import { collectionOf, pinsOf } from '@/state/pins';
import { useSession } from '@/state/session';
import { type TabData, useTabs } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { activeEnvironment, chooseEnvironment, hasChosenEnvironment } from '@/state/variables';
import { toast } from '@/ui/toast';

/** The collection the user is working in. Visiting an environment or settings keeps it. */
let current: string | null = null;
/** Collections for which the user declined the default environment, until the app closes. */
let refused = new Set<string>();
let hide: (() => void) | undefined;

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  current = null;
  refused = new Set();
  hide?.();
});

function follow(active: TabData | null): void {
  const collection = active?.type === 'item' ? collectionOf(active.id) : null;
  if (!collection || collection === current) return;
  const isFirst = current === null;
  current = collection;
  hide?.();
  // Right after opening a workspace the active environment is the one the user chose last time.
  if (refused.has(collection) || (isFirst && hasChosenEnvironment())) return;
  const pins = pinsOf(collection);
  const before = activeEnvironment();
  const [preferred] = pins;
  if (!preferred || (before && pins.includes(before))) return;
  chooseEnvironment(preferred);
  hide = toast(t('Switched to environment {name}', { name: nodeOf(preferred)?.name ?? '' }), {
    description: t('It is the default environment of {collection}.', {
      collection: nodeOf(collection)?.name ?? '',
    }),
    action: {
      label: t('Switch back'),
      run: () => {
        refused.add(collection);
        chooseEnvironment(before);
      },
    },
  });
}

useTabs.subscribe(({ active }, before) => {
  if (active !== before.active) follow(active);
});
