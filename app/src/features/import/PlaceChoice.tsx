import { t } from '@/i18n';
import { PlaceDialog } from '@/shell/place/PlaceDialog';
import { nodeOf, pathTo } from '@/state/tree';
import { Button } from '@/ui/Button';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import type { Choice } from './choices';
import styles from './PlaceChoice.module.css';

type Where = 'outside' | 'inside';

interface Props {
  choice: Choice;
  hasCollections: boolean;
  hasRequests: boolean;
  onChange: (change: Partial<Choice>) => void;
}

const nameOfPlace = (id: string) =>
  pathTo(id)
    .map(({ name }) => name)
    .join(' / ');

/** Stands on its own at the top level, or inside an existing collection. */
export function PlaceChoice({ choice, hasCollections, hasRequests, onChange }: Props) {
  const place = nodeOf(choice.place)?.id;
  const pick = async () => {
    const picked = await openDialog<string>((close) => (
      <PlaceDialog
        title={t('Where to put it')}
        label={t('Add to')}
        submitLabel={t('Choose this place')}
        initial={place ?? null}
        onClose={() => close()}
        onSubmit={close}
      />
    ));
    if (picked) onChange({ place: picked });
  };
  return (
    <section aria-label={t('Add to')} className={styles.place}>
      <span className={styles.label}>{t('Add to')}</span>
      <Segmented<Where>
        label={t('Add to')}
        value={place ? 'inside' : 'outside'}
        options={[
          { value: 'outside', label: hasCollections ? t('Top level') : t('New collection') },
          { value: 'inside', label: t('Inside an existing collection') },
        ]}
        onChange={(next) => {
          if (next === 'inside') void pick();
          else onChange({ place: null });
        }}
      />
      {place && (
        <Button size="sm" onClick={() => void pick()}>
          {nameOfPlace(place)}
        </Button>
      )}
      {!place && hasRequests && (
        <TextField
          label={t('New collection name')}
          showLabel={hasCollections}
          size="sm"
          value={choice.group ?? ''}
          onChange={(group) => onChange({ group })}
        />
      )}
    </section>
  );
}
