import { Tabs as Base } from '@base-ui/react/tabs';
import type { ReactNode } from 'react';
import styles from './SectionTabs.module.css';

export interface Section {
  id: string;
  label: string;
  /** Số nhỏ cạnh tên, ví dụ số header, hoặc `3/4`. */
  count?: number | string | undefined;
  /** Chấm nhỏ báo mục này có nội dung. */
  marked?: boolean | undefined;
}

interface Props {
  label: string;
  value: string;
  sections: Section[];
  onChange: (id: string) => void;
  /** Phần bên phải của hàng. */
  trailing?: ReactNode;
}

/** Hàng tên mục của một khung. Nội dung do nơi gọi tự vẽ theo `value`. */
export function SectionTabs({ label, value, sections, onChange, trailing }: Props) {
  return (
    <Base.Root
      className={styles.bar}
      value={value}
      onValueChange={(next) => onChange(String(next))}
    >
      <Base.List className={styles.list} aria-label={label} activateOnFocus>
        {sections.map(({ id, label, count, marked }) => (
          <Base.Tab key={id} value={id} className={styles.tab}>
            {label}
            {count ? <span className={styles.count}>{count}</span> : null}
            {marked && !count && <span className={styles.dot} />}
          </Base.Tab>
        ))}
      </Base.List>
      {trailing && <div className={styles.trailing}>{trailing}</div>}
    </Base.Root>
  );
}
