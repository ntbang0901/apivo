import clsx from 'clsx';
import { FolderPlus, Plus } from 'lucide-react';
import { useState } from 'react';
import type { Places } from '@/engine/api';
import { t } from '@/i18n';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Spinner } from '@/ui/Spinner';
import { createPlace } from './create';
import { PlaceExplorer } from './PlaceExplorer';
import styles from './PlaceExplorer.module.css';

/** The `value` while the user has picked a collection not yet created in the other workspace. */
export const TO_BE_MADE = 'moi';

interface Elsewhere {
  places: Places;
  /** The name of the collection to be created there, listed as if it existed. */
  made: string | null;
  /** Naming it also picks it, so `value` must become `TO_BE_MADE`. */
  onMake: (name: string) => void;
}

interface Props {
  value: string | null;
  onChange: (id: string | null) => void;
  label: string;
  without?: string[];
  elsewhere?: Elsewhere | undefined;
}

/** Picks a place inside a dialog that asks other things too, creating new ones on the spot. */
export function PlaceField({ value, onChange, label, without, elsewhere }: Props) {
  const [creating, setCreating] = useState(false);
  const here = useTree(({ nodes }) => nodes);
  const places = elsewhere && withMade(elsewhere);
  const at = value && (places?.nodes ?? here)[value] ? value : null;
  const go = (id: string | null) => {
    setCreating(false);
    onChange(id);
  };
  const create = async (name: string) => {
    if (!name || elsewhere) setCreating(false);
    if (!name) return;
    if (elsewhere) return elsewhere.onMake(name);
    const made = await createPlace(name, at);
    if (made) go(made);
  };
  return (
    <div className={styles.field}>
      <PlaceExplorer
        at={at}
        onGo={go}
        creating={creating}
        onStart={() => setCreating(true)}
        onCreate={create}
        label={label}
        places={places}
        without={without}
      />
      <Button
        size="sm"
        icon={at ? FolderPlus : Plus}
        unavailable={
          elsewhere && at ? t('In another workspace you can only create a collection') : undefined
        }
        onClick={() => setCreating(true)}
      >
        {at ? t('New folder') : t('New collection')}
      </Button>
    </div>
  );
}

/** Stands where `PlaceField` will be, at the same size, while the places are being read. */
export function PlaceWaiting() {
  return (
    <div className={styles.field}>
      <div className={clsx(styles.explorer, styles.waiting)}>
        <Spinner />
      </div>
      <Button size="sm" icon={Plus} disabled>
        {t('New collection')}
      </Button>
    </div>
  );
}

function withMade({ places, made }: Elsewhere): Places {
  if (!made) return places;
  const node = {
    id: TO_BE_MADE,
    kind: 'collection' as const,
    name: t('{name} (will be created)', { name: made }),
    parent: null,
    children: [],
    method: null,
    color: null,
    problem: null,
  };
  return {
    collections: [...places.collections, TO_BE_MADE],
    nodes: { ...places.nodes, [TO_BE_MADE]: node as never },
  };
}
