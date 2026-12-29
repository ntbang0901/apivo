import { Combobox as Base } from '@base-ui/react/combobox';
import clsx from 'clsx';
import { Check, ChevronDown } from 'lucide-react';
import { type ReactNode, useMemo } from 'react';
import { score } from '@/search/match';
import styles from './SearchSelect.module.css';
import look from './Select.module.css';

interface Option<T> {
  value: T;
  label: string;
  /** Other words that also find this item. */
  keywords?: string;
}

export interface OptionGroup<T> {
  label: string;
  options: Option<T>[];
}

interface Props<T> {
  /** The select's name, for screen readers. */
  label: string;
  /** The placeholder of the search box. */
  search: string;
  /** Shown when nothing is found. */
  nothing: string;
  value: T;
  groups: OptionGroup<T>[];
  onChange: (value: T) => void;
  /** How the selected item shows on the button. */
  display: ReactNode;
  className?: string | undefined;
}

/** A select for long lists: type to search, items grouped. */
export function SearchSelect<T extends string>(props: Props<T>) {
  const { label, search, nothing, value, onChange, display, className } = props;
  const groups = useMemo(
    () =>
      props.groups.map(({ label, options }) => ({
        label,
        items: options.map((option) => ({ ...option, group: label })),
      })),
    [props.groups],
  );
  type Item = (typeof groups)[number]['items'][number];
  const current = groups.flatMap(({ items }) => items).find((item) => item.value === value) ?? null;
  return (
    <Base.Root<Item>
      items={groups}
      value={current}
      onValueChange={(item) => item && onChange(item.value)}
      isItemEqualToValue={(a, b) => a.value === b.value}
      itemToStringLabel={(item) => item.label}
      filter={(item: Item, query) =>
        !query.trim() || score(query, `${item.group} ${item.label}`, item.keywords) > 0
      }
      autoHighlight
    >
      <Base.Trigger aria-label={label} className={clsx(look.trigger, className)}>
        <span className={look.value}>{display}</span>
        <ChevronDown size={13} aria-hidden className={look.arrow} />
      </Base.Trigger>
      <Base.Portal>
        <Base.Positioner className={look.positioner} sideOffset={4} align="start">
          <Base.Popup className={styles.popup} aria-label={label}>
            <Base.Input className={styles.search} placeholder={search} aria-label={search} />
            <Base.Empty className={styles.nothing}>{nothing}</Base.Empty>
            <Base.List className={styles.list}>
              {(group: (typeof groups)[number]) => (
                <Base.Group key={group.label} items={group.items}>
                  <Base.GroupLabel className={styles.group}>{group.label}</Base.GroupLabel>
                  <Base.Collection>
                    {(item: Item) => (
                      <Base.Item key={item.value} value={item} className={look.item}>
                        <span className={look.lead}>
                          <Base.ItemIndicator>
                            <Check size={14} aria-hidden />
                          </Base.ItemIndicator>
                        </span>
                        {item.label}
                      </Base.Item>
                    )}
                  </Base.Collection>
                </Base.Group>
              )}
            </Base.List>
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
