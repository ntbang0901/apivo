import { Checkbox as BaseCheckbox } from '@base-ui/react/checkbox';
import { Switch as BaseSwitch } from '@base-ui/react/switch';
import clsx from 'clsx';
import { Check, type LucideIcon, Minus } from 'lucide-react';
import type { KeyboardEvent, ReactNode } from 'react';
import styles from './Toggle.module.css';
import { Tooltip } from './Tooltip';

interface CheckboxProps {
  /** Hiện bên cạnh ô, hoặc chỉ đọc cho trình đọc màn hình khi `hideLabel`. */
  label: string;
  hideLabel?: boolean;
  checked: boolean;
  indeterminate?: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}

export function Checkbox({
  label,
  hideLabel,
  checked,
  indeterminate,
  disabled,
  onChange,
}: CheckboxProps) {
  const box = (
    <BaseCheckbox.Root
      className={styles.box}
      aria-label={hideLabel ? label : undefined}
      checked={checked}
      indeterminate={indeterminate ?? false}
      disabled={disabled ?? false}
      onCheckedChange={(next) => onChange(next)}
    >
      <BaseCheckbox.Indicator className={styles.mark}>
        {indeterminate ? <Minus size={11} strokeWidth={3} /> : <Check size={11} strokeWidth={3} />}
      </BaseCheckbox.Indicator>
    </BaseCheckbox.Root>
  );
  if (hideLabel) return box;
  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: ô của Base UI nằm ngay trong nhãn
    <label className={clsx(styles.line, disabled && styles.disabled)}>
      {box}
      {label}
    </label>
  );
}

interface SwitchProps {
  label: string;
  hint?: ReactNode;
  checked: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}

/** Bật tắt có hiệu lực ngay, có dòng giải thích bên dưới tên. */
export function Switch({ label, hint, checked, disabled, onChange }: SwitchProps) {
  return (
    // biome-ignore lint/a11y/noLabelWithoutControl: công tắc của Base UI nằm ngay trong nhãn
    <label className={clsx(styles.setting, disabled && styles.disabled)}>
      <span className={styles.words}>
        {label}
        {hint && <span className={styles.hint}>{hint}</span>}
      </span>
      <BaseSwitch.Root
        className={styles.switch}
        checked={checked}
        disabled={disabled ?? false}
        onCheckedChange={(next) => onChange(next)}
      >
        <BaseSwitch.Thumb className={styles.thumb} />
      </BaseSwitch.Root>
    </label>
  );
}

interface SegmentedProps<T> {
  label: string;
  value: T;
  options: { value: T; label: string; icon?: LucideIcon; hideLabel?: boolean }[];
  onChange: (value: T) => void;
  size?: 'sm' | 'md';
}

/** Chọn một trong vài kiểu, thấy hết các lựa chọn. */
export function Segmented<T extends string>({
  label,
  value,
  options,
  onChange,
  size = 'sm',
}: SegmentedProps<T>) {
  const current = Math.max(
    options.findIndex((option) => option.value === value),
    0,
  );
  const move = (event: KeyboardEvent<HTMLElement>) => {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const at = (current + step + options.length) % options.length;
    const next = options[at];
    if (next) onChange(next.value);
    event.currentTarget.querySelectorAll<HTMLElement>('[role="radio"]')[at]?.focus();
  };
  return (
    <div
      role="radiogroup"
      aria-label={label}
      tabIndex={-1}
      className={clsx(styles.segmented, styles[size])}
      onKeyDown={move}
    >
      {options.map(({ value: own, label, icon: Icon, hideLabel }, at) => {
        const segment = (
          // biome-ignore lint/a11y/useSemanticElements: nút gạt nhiều ngăn không vẽ được bằng input radio
          <button
            key={own}
            type="button"
            role="radio"
            aria-checked={own === value}
            tabIndex={at === current ? 0 : -1}
            aria-label={hideLabel ? label : undefined}
            className={styles.segment}
            onClick={() => onChange(own)}
          >
            {Icon && <Icon size={14} aria-hidden />}
            {!hideLabel && label}
          </button>
        );
        return hideLabel ? (
          <Tooltip key={own} content={label}>
            {segment}
          </Tooltip>
        ) : (
          segment
        );
      })}
    </div>
  );
}
