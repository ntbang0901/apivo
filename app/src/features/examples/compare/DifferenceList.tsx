import { ArrowDownUp, EyeOff, type LucideIcon, Minus, PencilLine, Plus } from 'lucide-react';
import { useState } from 'react';
import type { DifferenceKind } from '@/engine/api';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import styles from './compare.module.css';
import type { Difference } from './differences';

const ICONS: Record<DifferenceKind, LucideIcon> = {
  added: Plus,
  removed: Minus,
  changed: PencilLine,
  order: ArrowDownUp,
};

/** Showing a thousand lines at once would stutter, and nobody reads that far. */
const PAGE = 100;

interface Props {
  list: Difference[];
  /** The total number of differences, possibly more than the lines listed. */
  count: number;
  onOpen: (difference: Difference) => void;
  onIgnore: (place: string) => void;
}

/** Each difference as one short sentence. Clicking goes there. */
export function DifferenceList({ list, count, onOpen, onIgnore }: Props) {
  const [shown, setShown] = useState(PAGE);
  const rest = Math.min(list.length - shown, PAGE);
  return (
    <ul aria-label={t('Differences')} className={styles.list}>
      {list.slice(0, shown).map((one, index) => {
        const Icon = ICONS[one.kind];
        return (
          // Numbered by position, so ignoring one keeps the cursor on that line, now the next difference.
          <li key={index} className={styles.difference}>
            <button type="button" className={styles.open} onClick={() => onOpen(one)}>
              <Icon size={13} aria-hidden className={styles[one.kind]} />
              <span className={styles.sentence}>
                <span className={one.isCode ? styles.path : styles.place} title={one.place}>
                  {one.place}
                </span>
                <span className={styles.change} title={one.words}>
                  {one.words}
                </span>
              </span>
            </button>
            <Ignore places={one.ignores} onIgnore={onIgnore} />
          </li>
        );
      })}
      {rest > 0 && (
        <li>
          <Button size="sm" variant="ghost" onClick={() => setShown(shown + PAGE)}>
            {t('Show {count} more', { count: rest })}
          </Button>
        </li>
      )}
      {rest <= 0 && count > list.length && (
        <li className={styles.note}>
          {t('{count} more {count:difference|differences}. Only the first ones are listed.', {
            count: count - list.length,
          })}
        </li>
      )}
    </ul>
  );
}

/** For a difference inside an array it also asks: only this element, or the same place in every element. */
function Ignore({ places, onIgnore }: { places: string[]; onIgnore: Props['onIgnore'] }) {
  const [first, ...rest] = places;
  if (!first) return null;
  const label = t('Ignore this');
  if (!rest.length) {
    return <IconButton label={label} icon={EyeOff} size="sm" onClick={() => onIgnore(first)} />;
  }
  return (
    <Menu
      align="end"
      items={places.toReversed().map((place) => ({
        label: t('Ignore {place}', { place }),
        onSelect: () => onIgnore(place),
      }))}
    >
      <IconButton label={label} icon={EyeOff} size="sm" />
    </Menu>
  );
}
