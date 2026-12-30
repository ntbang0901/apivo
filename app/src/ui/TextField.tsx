import clsx from 'clsx';
import { Search, X } from 'lucide-react';
import { type ComponentProps, type ReactNode, type Ref, useId, useState } from 'react';
import { t } from '@/i18n';
import { IconButton } from './Button';
import styles from './TextField.module.css';

interface FieldProps {
  label: string;
  hint?: ReactNode;
  error?: string | null | undefined;
  /** `false` when the label is elsewhere; it is still read to screen readers. */
  showLabel?: boolean;
}

interface Props
  extends FieldProps,
    Omit<ComponentProps<'input'>, 'onChange' | 'value' | 'size' | 'placeholder'> {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string | undefined;
  mono?: boolean;
  selectOnFocus?: boolean;
  size?: 'sm' | 'md';
  /** A button right after the field, for example to choose a file. */
  action?: ReactNode;
}

export function TextField({
  label,
  hint,
  error,
  showLabel = true,
  value,
  onChange,
  mono,
  selectOnFocus,
  size = 'md',
  action,
  className,
  ...rest
}: Props) {
  const id = useId();
  const input = (
    <input
      id={id}
      value={value}
      onChange={(event) => onChange(event.target.value)}
      onFocus={selectOnFocus ? (event) => event.target.select() : undefined}
      aria-invalid={error ? true : undefined}
      aria-describedby={error || hint ? `${id}-note` : undefined}
      autoComplete="off"
      autoCorrect="off"
      spellCheck={false}
      className={clsx(styles.input, mono && 'mono', size === 'sm' && styles.sm, className)}
      {...rest}
    />
  );
  return (
    <Field id={id} label={label} hint={hint} error={error} showLabel={showLabel}>
      {action ? (
        <div className={styles.withAction}>
          {input}
          {action}
        </div>
      ) : (
        input
      )}
    </Field>
  );
}

export function Field({
  id,
  label,
  hint,
  error,
  showLabel = true,
  children,
}: FieldProps & { id: string; children: ReactNode }) {
  return (
    <div className={styles.field}>
      <label htmlFor={id} className={showLabel ? styles.label : 'sr-only'}>
        {label}
      </label>
      {children}
      {(error || hint) && (
        <div id={`${id}-note`} className={clsx(styles.note, error && styles.error)}>
          {error || hint}
        </div>
      )}
    </div>
  );
}

interface AreaProps extends FieldProps {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  autoFocus?: boolean;
}

/** A multiline field growing with its text up to a limit, then scrolling. */
export function TextArea({ label, hint, error, showLabel = true, onChange, ...rest }: AreaProps) {
  const id = useId();
  return (
    <Field id={id} label={label} hint={hint} error={error} showLabel={showLabel}>
      <textarea
        id={id}
        rows={3}
        onChange={(event) => onChange(event.target.value)}
        aria-invalid={error ? true : undefined}
        aria-describedby={error || hint ? `${id}-note` : undefined}
        className={clsx(styles.input, styles.area)}
        {...rest}
      />
    </Field>
  );
}

interface SearchProps {
  label: string;
  value: string;
  onChange: (value: string) => void;
  className?: string | undefined;
  autoFocus?: boolean;
  onKeyDown?: ComponentProps<'input'>['onKeyDown'];
  ref?: Ref<HTMLInputElement>;
  placeholder?: string;
  /** Replaces the magnifier icon, for example with a filter conditions button. */
  lead?: ReactNode;
}

export function SearchField({ label, value, onChange, className, lead, ...rest }: SearchProps) {
  return (
    <div className={clsx(styles.search, className)}>
      {lead ?? <Search size={13} aria-hidden />}
      <input
        type="search"
        aria-label={label}
        placeholder={label}
        value={value}
        onChange={(event) => onChange(event.target.value)}
        autoComplete="off"
        spellCheck={false}
        {...rest}
      />
      {value && (
        <IconButton label={t('Clear search')} icon={X} size="sm" onClick={() => onChange('')} />
      )}
    </div>
  );
}

/** The engine keeps these numbers in 32 bits. */
const MOST = 4_294_967_295;

interface NumberProps extends FieldProps {
  value: number | null;
  onChange: (value: number | null) => void;
  min?: number;
  max?: number;
  /** Leaving the field or pressing Enter, for places where a half-typed number must not take effect yet. */
  onDone?: () => void;
  /** Escape while typing, to go back to the saved number. */
  onCancel?: () => void;
  /** The unit shown after the field, for example `ms`. */
  unit?: string;
  placeholder?: string;
}

/** An empty field is `null`, meaning the default value. */
export function NumberField({
  value,
  onChange,
  min = 0,
  max = MOST,
  onDone,
  onCancel,
  unit,
  placeholder,
  ...field
}: NumberProps) {
  const id = useId();
  // The text being typed may not be a usable number yet: a field just cleared, or only the first digit of 14.
  const [typed, setTyped] = useState<string | null>(null);
  const change = (text: string) => {
    if (!/^\d*$/.test(text)) return;
    const number = Math.min(Number(text), max);
    setTyped(text && String(number));
    if (text === '') onChange(null);
    else if (number >= min) onChange(number);
  };
  return (
    <Field id={id} {...field}>
      <span className={styles.number}>
        <input
          id={id}
          inputMode="numeric"
          value={typed ?? value ?? ''}
          placeholder={placeholder}
          aria-invalid={field.error ? true : undefined}
          aria-describedby={field.error || field.hint ? `${id}-note` : undefined}
          onChange={(event) => change(event.target.value)}
          onBlur={() => {
            setTyped(null);
            onDone?.();
          }}
          onKeyDown={(event) => {
            if (event.key === 'Enter') onDone?.();
            if (event.key !== 'Escape' || !onCancel || typed === null) return;
            event.preventDefault();
            setTyped(null);
            onCancel();
          }}
          autoComplete="off"
          className={styles.input}
        />
        {unit && <span className={styles.unit}>{unit}</span>}
      </span>
    </Field>
  );
}
