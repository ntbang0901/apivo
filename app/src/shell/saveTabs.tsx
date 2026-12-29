import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { isDraft, shownName } from '@/state/drafts';
import { itemOf } from '@/state/examples';
import { recall, remember } from '@/state/memory';
import type { TabData } from '@/state/tabs';
import { openDialog } from '@/ui/dialogs';
import { toast, toastError } from '@/ui/toast';
import { PlaceDialog } from './place/PlaceDialog';
import { LAST_PLACE, placeAt, save } from './saving';

/**
 * Saves several tabs at once, keeping them open. Requests with no place are asked once for the whole group.
 */
export async function saveTabs(tabs: TabData[]): Promise<void> {
  const ids = [...new Set(tabs.flatMap((tab) => itemOf(tab) ?? []))];
  const unplaced = ids.filter((id) => isDraft(docOf(id)));
  let parent: string | undefined;
  if (unplaced.length) {
    parent = await openDialog<string>((close) => (
      <AskPlace count={unplaced.length} close={close} />
    ));
    if (!parent) return;
    remember(LAST_PLACE, parent);
  }
  let saved = 0;
  for (const id of ids) {
    const open = docOf(id);
    if (!isDraft(open)) {
      if (await save(id)) saved++;
      continue;
    }
    try {
      await placeAt(id, { parent: parent ?? '' }, shownName(open));
      saved++;
    } catch (error) {
      toastError(t("Couldn't save"), error);
    }
  }
  if (saved) toast(t('Saved {count} {count:tab|tabs}', { count: saved }), { kind: 'ok' });
}

function AskPlace({ count, close }: { count: number; close: (parent?: string) => void }) {
  return (
    <PlaceDialog
      title={t('Where should the unsaved requests go?')}
      description={t(
        '{count} {count:request|requests} without a collection will go where you choose.',
        {
          count,
        },
      )}
      initial={recall<string | null>(LAST_PLACE, null)}
      onClose={() => close()}
      onSubmit={close}
    />
  );
}
