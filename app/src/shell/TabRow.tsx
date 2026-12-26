import clsx from 'clsx';
import { Pin, X } from 'lucide-react';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { itemOf } from '@/state/examples';
import type { TabData } from '@/state/tabs';
import styles from './TabRow.module.css';
import { labelOf, tabName, tabPlace } from './tabNames';

interface Props {
  id: string;
  tab: TabData;
  current: boolean;
  onPoint: () => void;
  onChoose: () => void;
  /** Thiếu thì dòng không có nút đóng. */
  onClose?: (() => void) | undefined;
}

/** Một tab trong danh sách dọc: tên, chỗ nằm, và dấu chưa lưu. */
export function TabRow({ id, tab, current, onPoint, onChoose, onClose }: Props) {
  const dirty = useDocs(({ docs }) => Boolean(docs[itemOf(tab) ?? '']?.dirty));
  const Label = labelOf(tab);
  return (
    <div className={clsx(styles.row, current && styles.current)} onPointerMove={onPoint}>
      {/* biome-ignore lint/a11y/useKeyWithClickEvents: phím mũi tên và Enter do nơi chứa danh sách nhận */}
      <div
        ref={(row) => {
          if (current) row?.scrollIntoView({ block: 'nearest' });
        }}
        id={id}
        role="option"
        tabIndex={-1}
        aria-selected={current}
        className={styles.option}
        onClick={onChoose}
      >
        {Label && <Label tab={tab} />}
        <span className={styles.place}>{tabPlace(tab)}</span>
        {tab.pinned && <Pin size={12} role="img" aria-label={t('Đã ghim')} />}
        {dirty && <span role="img" aria-label={t('Chưa lưu')} className={styles.dot} />}
      </div>
      {onClose && (
        <button
          type="button"
          tabIndex={current ? 0 : -1}
          aria-label={t('Đóng tab {name}', { name: tabName(tab) })}
          className={styles.close}
          onClick={onClose}
        >
          <X size={13} aria-hidden />
        </button>
      )}
    </div>
  );
}
