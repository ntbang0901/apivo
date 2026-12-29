import type { Spot } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { suggestName } from '@/state/drafts';
import { nodeOf } from '@/state/tree';
import { confirm } from '@/ui/dialogs';
import { toast } from '@/ui/toast';
import { attempt } from './items';

/** The data type when dragging sends, so the collection tree recognizes them and saves them where dropped. */
export const HISTORY_DRAG = 'application/x-s1post-history';

/** Saves the requests of sends into the tree, earlier sends first. `name` is only used when saving one. */
export async function saveSends(ids: number[], place: Spot, name?: string): Promise<void> {
  const created: string[] = [];
  let unreadable = 0;
  await attempt(t("Couldn't save"), async () => {
    let { index } = place;
    for (const id of ids.toSorted((a, b) => a - b)) {
      const { doc, exact } = await call('history.request', { id });
      if (!exact) unreadable++;
      const spot = index === undefined ? place : { ...place, index: index++ };
      const named = { ...doc, name: name ?? suggestName(doc) };
      const item = await call('item.create', { doc: { kind: 'request', ...named }, place: spot });
      created.push(item.id);
    }
  });
  // If it fails midway the requests already saved stay, so it still reports them and offers undo.
  if (!created.length) return;
  const where = nodeOf(place.parent)?.name ?? '';
  toast(
    t('Saved {count} {count:request|requests} to “{where}”', { count: created.length, where }),
    {
      kind: unreadable ? 'warn' : 'ok',
      description: unreadable
        ? t("Passwords typed directly in the request can't be read back, so only **** is left.")
        : undefined,
      action: {
        label: t('Undo'),
        run: () => void attempt(t("Couldn't undo"), () => call('item.remove', { ids: created })),
      },
    },
  );
}

/** Deletes every unpinned send. Cannot be recovered, so it asks. */
export async function clearHistory(): Promise<void> {
  const usage = await attempt(t("Couldn't read the history"), () => call('history.usage'));
  if (!usage) return;
  const count = usage.count - usage.kept;
  if (!count) {
    toast(usage.kept ? t('Only pinned sends are left') : t('The history is empty'));
    return;
  }
  const ok = await confirm({
    title: t("Clear this workspace's history?"),
    message: usage.kept
      ? t(
          '{count} {count:send is|sends are} deleted from this machine permanently. {kept} pinned {kept:one is|ones are} kept.',
          {
            count,
            kept: usage.kept,
          },
        )
      : t(
          "{count} {count:send is|sends are} deleted from this machine permanently. This can't be undone.",
          { count },
        ),
    confirmLabel: t('Delete history'),
    danger: true,
  });
  if (!ok) return;
  await attempt(t("Couldn't delete the history"), async () => {
    await call('history.clear');
    toast(t('Send history deleted'), { kind: 'ok' });
  });
}
