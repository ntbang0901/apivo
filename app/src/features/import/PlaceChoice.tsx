import { useState } from 'react';
import { t } from '@/i18n';
import { PlacePicker } from '@/shell/PlacePicker';
import { nodeOf, pathTo } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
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

/** Đứng riêng ở cấp ngoài cùng, hay nằm trong một collection đang có. */
export function PlaceChoice({ choice, hasCollections, hasRequests, onChange }: Props) {
  const place = nodeOf(choice.place)?.id;
  const pick = async () => {
    const picked = await openDialog<string>((close) => (
      <PlaceDialog initial={place ?? null} close={close} />
    ));
    if (picked) onChange({ place: picked });
  };
  return (
    <section aria-label={t('Đặt vào')} className={styles.place}>
      <span className={styles.label}>{t('Đặt vào')}</span>
      <Segmented<Where>
        label={t('Đặt vào')}
        value={place ? 'inside' : 'outside'}
        options={[
          { value: 'outside', label: hasCollections ? t('Ngoài cùng') : t('Collection mới') },
          { value: 'inside', label: t('Trong collection đang có') },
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
          label={t('Tên collection mới')}
          showLabel={hasCollections}
          size="sm"
          value={choice.group ?? ''}
          onChange={(group) => onChange({ group })}
        />
      )}
    </section>
  );
}

function PlaceDialog({ initial, close }: { initial: string | null; close: (id?: string) => void }) {
  const [chosen, setChosen] = useState(initial);
  return (
    <Dialog
      title={t('Đặt vào đâu')}
      size="md"
      submitLabel={t('Chọn chỗ này')}
      submitDisabled={!nodeOf(chosen)}
      onClose={() => close()}
      onSubmit={() => chosen && close(chosen)}
    >
      <PlacePicker value={chosen} onChange={setChosen} />
    </Dialog>
  );
}
