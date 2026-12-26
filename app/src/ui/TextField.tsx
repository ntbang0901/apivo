import clsx from 'clsx';
import { Search, X } from 'lucide-react';
import { type ComponentProps, type ReactNode, type Ref, useId } from 'react';
import { t } from '@/i18n';
import { IconButton } from './Button';
import styles from './TextField.module.css';

interface FieldProps {
  label: string;
  hint?: ReactNode;
  error?: string | null | undefined;
  /** `false` khi nhãn đã nằm ở chỗ khác; nhãn vẫn được đọc cho trình đọc màn hình. */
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
  /** Nút nằm ngay sau ô, ví dụ để chọn file. */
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

interface SearchProps {
  label: string;
  value: string;
  onChange: (value: string) => void;
  className?: string | undefined;
  autoFocus?: boolean;
  onKeyDown?: ComponentProps<'input'>['onKeyDown'];
  ref?: Ref<HTMLInputElement>;
}

export function SearchField({ label, value, onChange, className, ...rest }: SearchProps) {
  return (
    <div className={clsx(styles.search, className)}>
      <Search size={13} aria-hidden />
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
        <IconButton label={t('Xóa ô tìm')} icon={X} size="sm" onClick={() => onChange('')} />
      )}
    </div>
  );
}

interface NumberProps extends FieldProps {
  value: number | null;
  onChange: (value: number | null) => void;
  min?: number;
  max?: number;
  /** Rời ô hoặc bấm Enter, cho nơi mà số đang gõ dở chưa được có tác dụng. */
  onDone?: () => void;
  /** Đơn vị hiện sau ô, ví dụ `ms`. */
  unit?: string;
  placeholder?: string;
}

/** Ô trống là `null`, nghĩa là dùng giá trị mặc định. */
export function NumberField({
  value,
  onChange,
  min = 0,
  max,
  onDone,
  unit,
  placeholder,
  ...field
}: NumberProps) {
  const id = useId();
  const change = (text: string) => {
    if (text === '') return onChange(null);
    const number = Number(text);
    if (Number.isInteger(number) && number >= min) onChange(max ? Math.min(number, max) : number);
  };
  return (
    <Field id={id} {...field}>
      <span className={styles.number}>
        <input
          id={id}
          inputMode="numeric"
          value={value ?? ''}
          placeholder={placeholder}
          onChange={(event) => change(event.target.value)}
          onBlur={onDone}
          onKeyDown={(event) => event.key === 'Enter' && onDone?.()}
          autoComplete="off"
          className={styles.input}
        />
        {unit && <span className={styles.unit}>{unit}</span>}
      </span>
    </Field>
  );
}
