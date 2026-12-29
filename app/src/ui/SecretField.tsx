import clsx from 'clsx';
import { Eye, EyeOff } from 'lucide-react';
import { type KeyboardEvent, type Ref, useId } from 'react';
import { t } from '@/i18n';
import { IconButton } from './Button';
import styles from './SecretField.module.css';
import { Field } from './TextField';

interface Props {
  label: string;
  showLabel?: boolean;
  hint?: string | undefined;
  value: string;
  onChange: (value: string) => void;
  seen: boolean;
  onSeen: (seen: boolean) => void;
  placeholder?: string | undefined;
  size?: 'sm' | 'md';
  /** Takes keys as soon as its panel opens. */
  firstFocus?: boolean;
  ref?: Ref<HTMLTextAreaElement>;
}

const MOST_ROWS = 6;

/** An input for a secret. Multiline, since private keys and certificates break when losing line breaks. */
export function SecretField(props: Props) {
  const { label, showLabel, hint, value, onChange, seen, onSeen, placeholder, size = 'md' } = props;
  const { firstFocus = false, ref } = props;
  const id = useId();
  // Like other form fields: Enter is done. Shift+Enter or pasting adds line breaks.
  const press = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.nativeEvent.isComposing || event.key !== 'Enter' || event.shiftKey) return;
    event.preventDefault();
    event.currentTarget.form?.requestSubmit();
  };
  return (
    <Field id={id} label={label} showLabel={showLabel ?? true} hint={hint}>
      <div className={clsx(styles.box, size === 'sm' && styles.sm)}>
        <textarea
          ref={ref}
          id={id}
          rows={Math.min(MOST_ROWS, value.split('\n').length)}
          value={value}
          placeholder={placeholder}
          data-first-focus={firstFocus || undefined}
          autoComplete="off"
          autoCorrect="off"
          autoCapitalize="off"
          spellCheck={false}
          className={clsx(styles.text, !seen && value && styles.hidden)}
          onChange={(event) => onChange(event.target.value)}
          onKeyDown={press}
        />
        <IconButton
          label={seen ? t('Hide value') : t('Show value')}
          icon={seen ? EyeOff : Eye}
          size="sm"
          onClick={() => onSeen(!seen)}
        />
      </div>
    </Field>
  );
}
