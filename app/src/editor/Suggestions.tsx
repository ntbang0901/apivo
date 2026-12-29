import clsx from 'clsx';
import type { ReactNode } from 'react';
import { t } from '@/i18n';
import { Floating } from '@/ui/Floating';
import styles from './Suggestions.module.css';
import type { Suggestion } from './suggest';

/** One selectable row in the list under the input. */
export interface Offer {
  key: string;
  content: ReactNode;
  run: () => void;
}

interface Props {
  id: string;
  list: readonly Offer[];
  /** `-1` while no row is selected. */
  current: number;
  /** As wide as what it hangs from, instead of just fitting its content. */
  wide: boolean;
  anchor: () => DOMRect | undefined;
  /** Without it, hovering only highlights a row and does not change which row Enter picks. */
  onPoint: ((index: number) => void) | undefined;
  onPick: (offer: Offer) => void;
}

export function Suggestions({ id, list, current, wide, anchor, onPoint, onPick }: Props) {
  return (
    <Floating
      id={id}
      role="listbox"
      aria-label={t('Suggestions')}
      anchor={anchor}
      wide={wide}
      className={clsx(styles.list, wide && styles.wide)}
    >
      {list.map((offer, index) => (
        // biome-ignore lint/a11y/useKeyWithClickEvents: arrows and Enter are handled by the input
        <div
          key={offer.key}
          ref={(row) => {
            if (index === current) row?.scrollIntoView({ block: 'nearest' });
          }}
          id={`${id}-${index}`}
          role="option"
          tabIndex={-1}
          aria-selected={index === current}
          className={clsx(styles.option, index === current && styles.current)}
          onPointerMove={() => onPoint?.(index)}
          // Keeps the cursor in the input.
          onPointerDown={(event) => event.preventDefault()}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => onPick(offer)}
        >
          {offer.content}
        </div>
      ))}
    </Floating>
  );
}

export function SuggestionRow({ label, detail, origin }: Suggestion) {
  return (
    <>
      <span className={styles.label}>{label}</span>
      {detail && <span className={styles.detail}>{detail}</span>}
      {origin && <span className={styles.origin}>{origin}</span>}
    </>
  );
}
