import type { CallFilter } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import styles from './Log.module.css';

export const NO_FILTER: CallFilter = { since: null, until: null };

const MINUTE = 60_000;

export function Filters({
  value,
  onChange,
}: {
  value: CallFilter;
  onChange: (value: CallFilter) => void;
}) {
  const change = (some: Partial<CallFilter>) => {
    const next = { ...value, ...some };
    const isEmpty = Object.values(next).every(
      (one) => one === null || one === '' || one === undefined,
    );
    onChange(isEmpty ? NO_FILTER : next);
  };
  const ago = value.since === null ? 0 : Math.round((Date.now() - value.since) / MINUTE);
  return (
    <div className={styles.filters}>
      <TextField
        label={t('Đường dẫn chứa')}
        size="sm"
        mono
        value={value.path ?? ''}
        onChange={(path) => change({ path })}
      />
      <Select
        size="sm"
        label={t('Method')}
        value={value.method ?? ''}
        options={[
          { value: '', label: t('Mọi method') },
          ...['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS'].map((one) => ({
            value: one,
            label: one,
          })),
        ]}
        onChange={(method) => change({ method })}
      />
      <Select
        size="sm"
        label={t('Loại')}
        value={value.kind ?? ''}
        options={[
          { value: '', label: t('Mọi loại') },
          { value: 'call', label: t('Lời gọi') },
          { value: 'system', label: t('Mock tự trả lời') },
        ]}
        onChange={(kind) => change({ kind })}
      />
      <Select
        size="sm"
        label={t('Status')}
        value={value.status ?? 0}
        options={[
          { value: 0, label: t('Mọi status') },
          ...[2, 3, 4, 5].map((one) => ({ value: one, label: `${one}xx` })),
        ]}
        onChange={(status) => {
          const { status: _, ...others } = value;
          onChange(status ? { ...others, status } : others);
        }}
      />
      <Select
        size="sm"
        label={t('Thời gian')}
        value={[0, 5, 60, 1440].find((one) => ago <= one) ?? 1440}
        options={[
          { value: 0, label: t('Mọi lúc') },
          { value: 5, label: t('5 phút qua') },
          { value: 60, label: t('1 giờ qua') },
          { value: 1440, label: t('24 giờ qua') },
        ]}
        onChange={(minutes) => change({ since: minutes ? Date.now() - minutes * MINUTE : null })}
      />
      <TextField
        label={t('Tên header')}
        size="sm"
        mono
        value={value.header ?? ''}
        onChange={(header) => change({ header })}
      />
      <TextField
        label={t('Giá trị header chứa')}
        size="sm"
        mono
        value={value.headerValue ?? ''}
        onChange={(headerValue) => change({ headerValue })}
      />
    </div>
  );
}
