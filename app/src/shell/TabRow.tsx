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
  /** Dòng tích được: đang tích hay chưa. Thiếu thì dòng không có ô tích. */
  checked?: boolean | undefined;
  /** Thiếu khi danh sách đã gom theo chỗ nằm, khỏi phải ghi lại trên từng dòng. */
  withPlace?: boolean;
  onPoint: () => void;
  onChoose: () => void;
  onOpen?: () => void;
  /** Thiếu thì dòng không có nút đóng. */
  onClose?: (() => void) | undefined;
}

/** Một tab trong danh sách dọc: tên, chỗ nằm, và dấu chưa lưu. */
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
      {/* biome-ignore lint/a11y/useKeyWithClickEvents: phím mũi tên và Enter do nơi chứa danh sách nhận */}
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
