import { useState } from 'react';
import type { TrashItem } from '@/engine/api';
import { call } from '@/engine/client';
import { type Destination, DestinationFields } from '@/features/parts/DestinationFields';
import { standsAlone } from '@/features/parts/items';
import { useLoaded } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { useSession } from '@/state/session';
import { Dialog } from '@/ui/Dialog';
import { namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { restoreTo } from './actions';

interface Props {
  items: TrashItem[];
  /** Why it could not return to its old place. */
  reason?: string | undefined;
  close: () => void;
}

/** Choose another place to bring deleted things back to. */
export function RestoreDialog({ items, reason, close }: Props) {
  const { workspace } = useSession();
  const [destination, setDestination] = useState<Destination>({
    path: workspace?.path ?? null,
    parent: null,
    made: null,
  });
  const [busy, setBusy] = useState(false);
  const { path, parent } = destination;
  const isRoot = items.every(({ kind }) => standsAlone(kind));
  const { value: places, problem } = useLoaded(path === workspace?.path ? null : path, () =>
    call('item.places', { path: path ?? '' }),
  );
  const submit = async () => {
    setBusy(true);
    const isDone = await restoreTo(items, destination);
    setBusy(false);
    if (isDone) close();
  };
  return (
    <Dialog
      title={
        items.length === 1
          ? t('Restore “{name}” elsewhere', { name: namedOr(items[0]?.name) })
          : t('Restore {count} {count:item|items} elsewhere', { count: items.length })
      }
      size="md"
      submitLabel={t('Restore')}
      submitDisabled={!path || problem !== null || (!isRoot && !parent)}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      {reason && <Banner kind="warn">{reason}</Banner>}
      <DestinationFields
        value={destination}
        onChange={setDestination}
        isRoot={isRoot}
        places={places}
        problem={problem}
      />
    </Dialog>
  );
}
