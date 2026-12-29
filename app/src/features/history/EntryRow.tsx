import clsx from 'clsx';
import { MoreHorizontal, Pin } from 'lucide-react';
import type { HistoryEntry } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { MethodLabel } from '@/ui/Labels';
import { Menu } from '@/ui/Menu';
import { timeOf } from '../parts/days';
import styles from './HistoryList.module.css';
import { menuFor } from './menu';
import { keyOf, nameOfEntry, shownAddress, splitAddress } from './rows';
import { SendStatus, statusWords } from './SendStatus';

interface Props {
  entry: HistoryEntry;
  top: number;
  selected: boolean;
  /** Showing in the current tab's response pane. */
  current: boolean;
}

export function EntryRow({ entry, top, selected, current }: Props) {
  const address = shownAddress(entry.url) || t('No URL');
  const [head, tail] = splitAddress(address);
  const name = nameOfEntry(entry);
  // A saved request with an empty name. An unnamed draft carries a default name, so it does not count.
  const isBlank = entry.name === '' && entry.item !== null;
  const time = timeOf(entry.at);
  const words = [
    `${entry.method} ${address}`,
    statusWords(entry),
    isBlank ? namedOr('') : name,
    time,
  ];
  return (
    // biome-ignore lint/a11y/useFocusableInteractive: the list holds focus and reports the current row with aria-activedescendant
    <div
      id={keyOf(entry.id)}
      role="option"
      aria-label={[...words, entry.kept && t('Pinned')].filter(Boolean).join(', ')}
      aria-selected={selected}
      data-id={entry.id}
      draggable
      title={entry.url}
      className={clsx(styles.row, current && styles.current)}
      style={{ transform: `translateY(${top}px)` }}
    >
      <div className={styles.line}>
        <MethodLabel method={entry.method} short column />
        <span className={styles.address}>
          <span className={styles.head}>{head}</span>
          <span className={styles.tail}>{tail}</span>
        </span>
        <SendStatus entry={entry} />
      </div>
      <div className={clsx(styles.line, styles.under)}>
        <span className={styles.name}>
          {isBlank ? <ItemName name="" /> : name || (entry.error && sentence(entry.error))}
        </span>
        <span className={styles.time}>
          {entry.kept && <Pin size={11} aria-hidden />}
          {time}
        </span>
      </div>
      <span className={styles.more}>
        <Menu align="end" items={() => menuFor([entry])}>
          <IconButton
            label={t('More actions for the send to {address}', { address })}
            icon={MoreHorizontal}
            size="sm"
            tabIndex={-1}
            onClick={(event) => event.stopPropagation()}
          />
        </Menu>
      </span>
    </div>
  );
}
