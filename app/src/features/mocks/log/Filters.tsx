import type { CallFilter } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import styles from './Log.module.css';

/** `minutes` counts back from the time of reading, so "last 5 minutes" is always the latest 5. */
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
        label={t('Path contains')}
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
          { value: '', label: t('Any method') },
          ...['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'OPTIONS'].map((one) => ({
            value: one,
            label: one,
          })),
        ]}
        onChange={(method) => change({ method })}
      />
      <Select
        size="sm"
        label={t('Type')}
        value={value.kind ?? ''}
        options={[
          { value: '', label: t('All types') },
          { value: 'call', label: t('Call') },
          { value: 'system', label: t('Answered by the mock itself') },
          { value: 'script', label: t('Code output') },
          { value: 'state', label: t('State changes') },
        ]}
        onChange={(kind) => change({ kind })}
      />
      <Select
        size="sm"
        label={t('Status')}
        value={value.status ?? ANY}
        options={[
          { value: ANY, label: t('Any status') },
          ...[2, 3, 4, 5].map((one) => ({ value: one, label: `${one}xx` })),
          { value: 0, label: t('No answer') },
        ]}
        onChange={(status) => change({ status })}
      />
      <Select
        size="sm"
        label={t('Time')}
        value={value.minutes ?? ANY}
        options={[
          { value: ANY, label: t('Any time') },
          { value: 5, label: t('Last 5 minutes') },
          { value: 60, label: t('Last hour') },
          { value: 1440, label: t('Last 24 hours') },
        ]}
        onChange={(minutes) => change({ minutes })}
      />
      <TextField
        label={t('Header name')}
        size="sm"
        mono
        value={value.header ?? ''}
        onChange={(header) => change({ header })}
      />
      <TextField
        label={t('Header value contains')}
        size="sm"
        mono
        value={value.headerValue ?? ''}
        onChange={(headerValue) => change({ headerValue })}
      />
    </div>
  );
}
