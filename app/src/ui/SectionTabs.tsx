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
  /** A small number beside the name, for example the header count, or `3/4`. */
  count?: number | string | undefined;
  /** A small dot saying the section has content. */
  marked?: boolean | undefined;
  icon?: LucideIcon | undefined;
}

interface Props {
  label: string;
  value: string;
  sections: Section[];
  onChange: (id: string) => void;
  /** The right part of the row, wrapping to its own line when sections need room. */
  trailing?: ReactNode;
}

/**
 * The section name row of a pane. The caller draws content by `value`. Sections without room go into the "…"
 * button.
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
            // The text is in `data-text` so there are not two copies in the page.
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
