import { Select as Base } from '@base-ui/react/select';
import clsx from 'clsx';
import { Check, ChevronDown, type LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';
import styles from './Select.module.css';

export interface Option<T> {
  value: T;
  label: string;
  /** A small explanation line under the name. */
  description?: string;
  icon?: LucideIcon;
}

interface Props<T> {
  /** The select's name, for screen readers. */
  label: string;
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
  size?: 'sm' | 'md';
  /** No border, used in toolbars and tables. */
  plain?: boolean;
  disabled?: boolean;
  className?: string;
  id?: string;
  /** Takes the first focus when its dialog opens. */
  firstFocus?: boolean;
  /** Replaces how the selected value shows. */
  display?: ReactNode;
}

export function Select<T extends string | number | boolean | null>({
  label,
  value,
  options,
  onChange,
  size = 'md',
  plain = false,
  disabled = false,
  className,
  id,
  firstFocus = false,
  display,
}: Props<T>) {
  const current = options.find((option) => option.value === value);
  return (
    <Base.Root
      items={options}
      value={value}
      disabled={disabled}
      onValueChange={(next) => onChange(next as T)}
    >
      <Base.Trigger
        id={id}
        data-first-focus={firstFocus || undefined}
        aria-label={label}
        className={clsx(
          styles.trigger,
          size === 'sm' && styles.sm,
          plain && styles.plain,
          className,
        )}
      >
        <span className={styles.value}>{display ?? current?.label ?? String(value ?? '')}</span>
        <ChevronDown size={13} aria-hidden className={styles.arrow} />
      </Base.Trigger>
      <Base.Portal>
        <Base.Positioner
          className={styles.positioner}
          alignItemWithTrigger={false}
          sideOffset={4}
          align="start"
        >
          <Base.Popup className={styles.popup}>
            {options.map(({ value, label, description, icon: Icon }) => (
              <Base.Item key={String(value)} value={value} className={styles.item}>
                <span className={styles.lead}>
                  <Base.ItemIndicator>
                    <Check size={14} aria-hidden />
                  </Base.ItemIndicator>
                </span>
                {Icon && <Icon size={14} aria-hidden />}
                <span className={styles.text}>
                  <Base.ItemText>{label}</Base.ItemText>
                  {description && <span className={styles.description}>{description}</span>}
                </span>
              </Base.Item>
            ))}
          </Base.Popup>
        </Base.Positioner>
      </Base.Portal>
    </Base.Root>
  );
}
