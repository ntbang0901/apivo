import { type ReactNode, useId } from 'react';
import { t } from '@/i18n';
import { type Option, Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import type { Draft } from './draft';
import styles from './stores.module.css';

export interface FieldsProps {
  draft: Draft;
  change: (some: Partial<Draft>) => void;
  /**
   * Names of the stored keys of the connection being edited. Empty for a new one or after the server changed.
   */
  filled: string[];
}

interface SecretProps extends FieldsProps {
  name: string;
  label: string;
  hint?: ReactNode;
}

/** Sign-in keys are never read back, so the field of an existing key is left empty. */
export function Secret({ draft, change, filled, name, label, hint }: SecretProps) {
  return (
    <TextField
      label={label}
      type="password"
      mono
      value={draft.secrets[name] ?? ''}
      placeholder={filled.includes(name) ? t('Saved. Type here to replace.') : undefined}
      hint={hint}
      onChange={(value) => change({ secrets: { ...draft.secrets, [name]: value } })}
    />
  );
}

export function Choice<T extends string>({
  label,
  value,
  options,
  onChange,
  hint,
}: {
  label: string;
  value: T;
  options: Option<T>[];
  onChange: (value: T) => void;
  hint?: ReactNode;
}) {
  const id = useId();
  return (
    <Field id={id} label={label} hint={hint}>
      <Select id={id} label={label} value={value} options={options} onChange={onChange} />
    </Field>
  );
}

/** The part rarely touched. Opens by itself when it already has text. */
export function Advanced({ filled, children }: { filled: boolean; children: ReactNode }) {
  return (
    <details className={styles.advanced} open={filled || undefined}>
      <summary>{t('Advanced')}</summary>
      <div className={styles.inside}>{children}</div>
    </details>
  );
}
