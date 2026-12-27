import type { CallFilter } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import styles from './Log.module.css';

/** `minutes` là khoảng tính ngược từ lúc đọc, để "5 phút qua" luôn là 5 phút gần nhất. */
export type LogFilter = Omit<CallFilter, 'since' | 'until'> & { minutes?: number };

export const NO_FILTER: LogFilter = {};

const ANY = -1;
const isSet = (one: unknown) => one !== '' && one !== undefined && one !== null && one !== ANY;

export function Filters({
  value,
  onChange,
}: {
  value: LogFilter;
  onChange: (value: LogFilter) => void;
}) {
  const change = (some: LogFilter) => {
    const left = Object.entries({ ...value, ...some }).filter(([, one]) => isSet(one));
    onChange(left.length ? Object.fromEntries(left) : NO_FILTER);
  };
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
          { value: 'script', label: t('Code in ra') },
          { value: 'state', label: t('Đổi state') },
        ]}
        onChange={(kind) => change({ kind })}
      />
      <Select
        size="sm"
        label={t('Status')}
        value={value.status ?? ANY}
        options={[
          { value: ANY, label: t('Mọi status') },
          ...[2, 3, 4, 5].map((one) => ({ value: one, label: `${one}xx` })),
          { value: 0, label: t('Không trả lời') },
        ]}
        onChange={(status) => change({ status })}
      />
      <Select
        size="sm"
        label={t('Thời gian')}
        value={value.minutes ?? ANY}
        options={[
          { value: ANY, label: t('Mọi lúc') },
          { value: 5, label: t('5 phút qua') },
          { value: 60, label: t('1 giờ qua') },
          { value: 1440, label: t('24 giờ qua') },
        ]}
        onChange={(minutes) => change({ minutes })}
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
