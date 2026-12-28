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

interface AreaProps extends FieldProps {
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  autoFocus?: boolean;
}

/** Ô nhiều dòng, cao dần theo chữ tới một mức rồi cuộn. */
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
  /** Thay cho biểu tượng kính lúp, ví dụ nút điều kiện lọc. */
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

/** Phần ruột giữ các con số này trong 32 bit. */
const MOST = 4_294_967_295;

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
  max = MOST,
  onDone,
  unit,
  placeholder,
  ...field
}: NumberProps) {
  const id = useId();
  // Chữ đang gõ có thể chưa thành số dùng được: ô vừa xóa trống, hay mới gõ chữ số đầu của 14.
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
          onChange={(event) => change(event.target.value)}
          onBlur={() => {
            setTyped(null);
            onDone?.();
          }}
          onKeyDown={(event) => event.key === 'Enter' && onDone?.()}
          autoComplete="off"
          className={styles.input}
        />
        {unit && <span className={styles.unit}>{unit}</span>}
      </span>
    </Field>
  );
}
