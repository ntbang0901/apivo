import clsx from 'clsx';
import { Check, Pin, X } from 'lucide-react';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { itemOf } from '@/state/examples';
import type { TabData } from '@/state/tabs';
import { TabLabel } from './TabLabel';
import styles from './TabRow.module.css';
import { tabName, tabPlace } from './tabNames';

interface Props {
  id: string;
  tab: TabData;
  current: boolean;
  /** A checkable row: checked or not. Without it the row has no checkbox. */
  checked?: boolean | undefined;
  /** Missing when the list is already grouped by location, so it need not be repeated per row. */
  withPlace?: boolean;
  onPoint: () => void;
  onChoose: () => void;
  onOpen?: () => void;
  /** Without it the row has no close button. */
  onClose?: (() => void) | undefined;
}

/** A tab in a vertical list: name, location and unsaved mark. */
export function TabRow({
  id,
  tab,
  current,
  checked,
  withPlace = true,
  onPoint,
  onChoose,
  onOpen,
  onClose,
}: Props) {
  const dirty = useDocs(({ docs }) => Boolean(docs[itemOf(tab) ?? '']?.dirty));
  return (
    <div className={clsx(styles.row, current && styles.current)} onPointerMove={onPoint}>
      {/* biome-ignore lint/a11y/useKeyWithClickEvents: arrows and Enter are handled by the list's container */}
      <div
        ref={(row) => {
          if (current) row?.scrollIntoView({ block: 'nearest' });
        }}
        id={id}
        role="option"
        tabIndex={-1}
        aria-selected={current}
        aria-checked={checked}
        className={styles.option}
        onClick={onChoose}
        onDoubleClick={onOpen}
      >
        {checked !== undefined && (
          <span aria-hidden className={styles.box} data-checked={checked || undefined}>
            {checked && <Check size={11} strokeWidth={3} />}
          </span>
        )}
        <TabLabel tab={tab} />
        <span className={styles.place}>{withPlace && tabPlace(tab)}</span>
        {tab.pinned && <Pin size={12} role="img" aria-label={t('Pinned')} />}
        {dirty && <span role="img" aria-label={t('Unsaved')} className={styles.dot} />}
      </div>
      {onClose && (
        <button
          type="button"
          tabIndex={current ? 0 : -1}
          aria-label={t('Close tab {name}', { name: tabName(tab) })}
          className={styles.close}
          onClick={onClose}
        >
          <X size={13} aria-hidden />
        </button>
      )}
    </div>
  );
}
