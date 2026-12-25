import clsx from 'clsx';
import { t } from '@/i18n';
import { Floating } from '@/ui/Floating';
import styles from './Suggestions.module.css';
import type { Suggestion } from './suggest';

interface Props {
  id: string;
  list: Suggestion[];
  current: number;
  anchor: () => DOMRect | undefined;
  onPoint: (index: number) => void;
  onPick: (suggestion: Suggestion) => void;
}

export function Suggestions({ id, list, current, anchor, onPoint, onPick }: Props) {
  return (
    <Floating
      id={id}
      role="listbox"
      aria-label={t('Gợi ý')}
      anchor={anchor}
      className={styles.list}
    >
      {list.map((suggestion, index) => (
        // biome-ignore lint/a11y/useKeyWithClickEvents: phím mũi tên và Enter do ô nhập nhận
        <div
          key={suggestion.label}
          ref={(row) => {
            if (index === current) row?.scrollIntoView({ block: 'nearest' });
          }}
          id={`${id}-${index}`}
          role="option"
          tabIndex={-1}
          aria-selected={index === current}
          className={clsx(styles.option, index === current && styles.current)}
          onPointerMove={() => onPoint(index)}
          // Giữ con trỏ ở lại ô nhập.
          onPointerDown={(event) => event.preventDefault()}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => onPick(suggestion)}
        >
          <span className={styles.label}>{suggestion.label}</span>
          {suggestion.detail && <span className={styles.detail}>{suggestion.detail}</span>}
          {suggestion.origin && <span className={styles.origin}>{suggestion.origin}</span>}
        </div>
      ))}
    </Floating>
  );
}
