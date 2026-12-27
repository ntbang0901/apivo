import { type ReactNode, useId } from 'react';
import { t } from '@/i18n';
import { type Option, Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import type { Draft } from './draft';
import styles from './stores.module.css';

export interface FieldsProps {
  draft: Draft;
  change: (some: Partial<Draft>) => void;
  /** Tên những khóa đang cất của kết nối được sửa. Trống khi nối mới hay khi đã đổi máy chủ. */
  filled: string[];
}

interface SecretProps extends FieldsProps {
  name: string;
  label: string;
  hint?: ReactNode;
}

/** Khóa đăng nhập không bao giờ được đọc lại, nên ô của khóa đang có để trống. */
export function Secret({ draft, change, filled, name, label, hint }: SecretProps) {
  return (
    <TextField
      label={label}
      type="password"
      mono
      value={draft.secrets[name] ?? ''}
      placeholder={filled.includes(name) ? t('Đang có. Gõ vào đây để thay.') : undefined}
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

/** Phần ít khi phải đụng tới. Mở sẵn khi trong đó đã có chữ. */
export function Advanced({ filled, children }: { filled: boolean; children: ReactNode }) {
  return (
    <details className={styles.advanced} open={filled || undefined}>
      <summary>{t('Nâng cao')}</summary>
      <div className={styles.inside}>{children}</div>
    </details>
  );
}
