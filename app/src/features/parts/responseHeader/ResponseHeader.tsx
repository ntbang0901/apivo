import { Tabs } from '@base-ui/react/tabs';
import clsx from 'clsx';
import { ChevronDown } from 'lucide-react';
import { type ReactNode, useRef } from 'react';
import { t } from '@/i18n';
import type { EditorSection } from '@/shell/registry';
import { type SectionRow, useSectionJump } from '@/state/sectionJump';
import { Menu } from '@/ui/Menu';
import { useSectionStates } from '../sections';
import { useFitRow } from './fitRow';
import styles from './ResponseHeader.module.css';

interface Props {
  id: string;
  /** The section row's name, for screen readers. */
  label: string;
  sections: EditorSection[];
  current: string;
  onChange: (section: string) => void;
  /** Tools right after the section names. */
  tools?: ReactNode;
  /** Status and tools at the other end of the row. */
  children?: ReactNode;
  /** Each section can be opened by number key while this item is in use. */
  row?: SectionRow;
  /** The status is a whole sentence with a button, so it wraps instead of being dropped. */
  wraps?: boolean;
}

/** The first row of the response pane: section names on the left, the send result on the right. */
export function ResponseHeader(props: Props) {
  const { id, label, sections, current, onChange, tools, children, wraps, row: keys } = props;
  const states = useSectionStates(id, sections);
  const row = useRef<HTMLDivElement>(null);
  useFitRow(row);
  const shown = sections.flatMap((section, index) => {
    const state = states[index];
    if (!state?.isShown || section.under) return [];
    return { ...section, ...state, name: section.title() };
  });
  useSectionJump(
    keys,
    id,
    shown.map((section) => section.id),
    onChange,
  );
  // While viewing a part nested under a section, that section stays selected.
  const opened = sections.find((section) => section.id === current)?.under ?? current;
  const open = shown.find((section) => section.id === opened);
  return (
    <div ref={row} className={clsx(styles.row, wraps && styles.wraps)} data-response-row="head">
      <Tabs.Root value={opened} onValueChange={(next) => onChange(String(next))}>
        <Tabs.List className={styles.tabs} aria-label={label} activateOnFocus>
          {shown.map((section) => (
            <Tabs.Tab
              key={section.id}
              value={section.id}
              className={styles.tab}
              disabled={section.notYet !== undefined}
              title={section.notYet?.()}
            >
              {section.name}
              <Mark {...section} />
            </Tabs.Tab>
          ))}
        </Tabs.List>
      </Tabs.Root>
      <div className={styles.collapsed}>
        <Menu
          items={() =>
            shown.map((section) => ({
              label: section.name,
              hint: typeof section.mark === 'boolean' ? undefined : section.mark || undefined,
              checked: section.id === opened,
              disabled: section.notYet !== undefined,
              onSelect: () => onChange(section.id),
            }))
          }
        >
          <button
            type="button"
            className={styles.tab}
            aria-label={t('Response section: {name}', { name: open?.name ?? '' })}
          >
            {open?.name}
            <ChevronDown size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
          </button>
        </Menu>
        {shown.map(
          (section) =>
            section.brief &&
            section.id !== opened &&
            typeof section.mark === 'string' && (
              <button
                key={section.id}
                type="button"
                className={styles.tab}
                data-shed="7"
                onClick={() => onChange(section.id)}
              >
                {section.brief()}
                <Mark {...section} />
              </button>
            ),
        )}
      </div>
      {tools && <span className={styles.divider} />}
      {tools}
      <div className={styles.end}>{children}</div>
    </div>
  );
}

interface MarkProps {
  mark: number | string | boolean | undefined;
  isFailing: boolean;
}

function Mark({ mark, isFailing }: MarkProps) {
  if (mark === true) return <span className={clsx(styles.dot, isFailing && styles.failing)} />;
  if (!mark) return null;
  return <span className={clsx(styles.count, isFailing && styles.failing)}>{mark}</span>;
}
