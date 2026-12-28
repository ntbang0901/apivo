import clsx from 'clsx';
import type { ReactNode } from 'react';
import { t } from '@/i18n';
import { Floating } from '@/ui/Floating';
import styles from './Suggestions.module.css';
import type { Suggestion } from './suggest';

/** Một dòng chọn được trong danh sách dưới ô nhập. */
export interface Offer {
  key: string;
  content: ReactNode;
  run: () => void;
}

interface Props {
  id: string;
  list: readonly Offer[];
  /** `-1` khi chưa dòng nào được chọn. */
  current: number;
  /** Rộng bằng chỗ treo, thay vì vừa đủ cho nội dung. */
  wide: boolean;
  anchor: () => DOMRect | undefined;
  /** Thiếu thì rê chuột qua chỉ làm sáng dòng, không đổi dòng mà Enter sẽ chọn. */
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
        // biome-ignore lint/a11y/useKeyWithClickEvents: phím mũi tên và Enter do ô nhập nhận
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
          // Giữ con trỏ ở lại ô nhập.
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
