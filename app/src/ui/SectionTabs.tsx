import { Tabs as Base } from '@base-ui/react/tabs';
import { type LucideIcon, MoreHorizontal } from 'lucide-react';
import type { ReactNode } from 'react';
import { t } from '@/i18n';
import { IconButton } from './Button';
import { Menu } from './Menu';
import styles from './SectionTabs.module.css';
import { useFit } from './useFit';

const ICON = { size: 15, strokeWidth: 1.2, absoluteStrokeWidth: true };

export interface Section {
  id: string;
  label: string;
  /** Số nhỏ cạnh tên, ví dụ số header, hoặc `3/4`. */
  count?: number | string | undefined;
  /** Chấm nhỏ báo mục này có nội dung. */
  marked?: boolean | undefined;
  icon?: LucideIcon | undefined;
}

interface Props {
  label: string;
  value: string;
  sections: Section[];
  onChange: (id: string) => void;
  /** Phần bên phải của hàng, xuống hàng riêng khi các mục cần chỗ. */
  trailing?: ReactNode;
}

/**
 * Hàng tên mục của một khung. Nội dung do nơi gọi tự vẽ theo `value`. Mục không đủ chỗ thì dồn vào
 * nút "…".
 */
export function SectionTabs({ label, value, sections, onChange, trailing }: Props) {
  const current = Math.max(
    sections.findIndex(({ id }) => id === value),
    0,
  );
  const { room, ruler, shown } = useFit(sections.length, current);
  const hidden = sections.filter((_, index) => !shown.includes(index));
  return (
    <Base.Root
      className={styles.bar}
      value={value}
      onValueChange={(next) => onChange(String(next))}
    >
      <div ref={room} className={styles.room}>
        <Base.List className={styles.list} aria-label={label} activateOnFocus>
          {shown.map((index) => {
            const section = sections[index] as Section;
            return (
              <Base.Tab key={section.id} value={section.id} className={styles.tab}>
                {section.icon && <section.icon {...ICON} aria-hidden />}
                {section.label}
                {section.count ? <span className={styles.count}>{section.count}</span> : null}
                {section.marked && !section.count && <span className={styles.dot} />}
              </Base.Tab>
            );
          })}
        </Base.List>
        {hidden.length > 0 && (
          <Menu
            items={() =>
              hidden.map(({ id, label, count, marked }) => ({
                label,
                hint: count || (marked ? '•' : undefined),
                onSelect: () => onChange(id),
              }))
            }
          >
            <IconButton label={t('More sections')} icon={MoreHorizontal} size="sm" />
          </Menu>
        )}
        <div ref={ruler} className={styles.ruler} aria-hidden>
          {sections.map(({ id, label, count, marked, icon: Icon }) => (
            // Chữ nằm trong `data-text` để không có hai bản trong trang.
            <span key={id} className={styles.tab} data-active>
              {Icon && <Icon {...ICON} />}
              <span data-text={label} />
              {count ? <span className={styles.count} data-text={count} /> : null}
              {marked && !count && <span className={styles.dot} />}
            </span>
          ))}
          <span className={styles.more} />
        </div>
      </div>
      {trailing && <div className={styles.trailing}>{trailing}</div>}
    </Base.Root>
  );
}
