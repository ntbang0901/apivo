import { FileUp } from 'lucide-react';
import type { RunEntry, RunSource } from '@/engine/api';
import { t } from '@/i18n';
import { nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { SearchField } from '@/ui/TextField';
import { importRun } from '../files';
import { sourceName } from '../words';
import styles from './RunList.module.css';
import { collectionOf, type Order, type Verdict, type Wanted } from './table';

interface Props {
  wanted: Wanted;
  onChange: (wanted: Wanted) => void;
  /** Mọi lần chạy, để chỉ mời những lựa chọn có thật. */
  list: RunEntry[];
  withCollection: boolean;
}

export function Filters({ wanted, onChange, list, withCollection }: Props) {
  const change = (some: Partial<Wanted>) => onChange({ ...wanted, ...some });
  const collections = [...new Set(list.map(collectionOf))].flatMap((id) => nodeOf(id) ?? []);
  const environments = [...new Set(list.map((entry) => entry.environmentName))].filter(Boolean);
  const sources = [...new Set(list.map(({ source }) => source))];
  return (
    <div className={styles.filters}>
      <SearchField
        label={t('Search runs')}
        value={wanted.query}
        onChange={(query) => change({ query })}
        className={styles.search}
      />
      {withCollection && collections.length > 1 && (
        <Select
          size="sm"
          label={t('Collections')}
          value={wanted.collection}
          options={[
            { value: '', label: t('All collections') },
            ...collections.map(({ id, name }) => ({ value: id, label: name })),
          ]}
          onChange={(collection) => change({ collection })}
        />
      )}
      {environments.length > 0 && (
        <Select
          size="sm"
          label={t('Environment')}
          value={wanted.environment}
          options={[
            { value: '', label: t('All environments') },
            ...environments.map((name) => ({ value: name, label: name })),
          ]}
          onChange={(environment) => change({ environment })}
        />
      )}
      <Select<Verdict>
        size="sm"
        label={t('Results')}
        value={wanted.verdict}
        options={[
          { value: 'all', label: t('All results') },
          { value: 'good', label: t('All passed') },
          { value: 'bad', label: t('With failures') },
          { value: 'cut', label: t('Not finished') },
        ]}
        onChange={(verdict) => change({ verdict })}
      />
      {sources.length > 1 && (
        <Select<RunSource | ''>
          size="sm"
          label={t('Source')}
          value={wanted.source}
          options={[
            { value: '', label: t('All sources') },
            ...sources.map((value) => ({ value, label: sourceName(value) })),
          ]}
          onChange={(source) => change({ source })}
        />
      )}
      <Select<Order>
        size="sm"
        label={t('Order')}
        value={wanted.order}
        options={[
          { value: 'newest', label: t('Newest first') },
          { value: 'oldest', label: t('Oldest first') },
          { value: 'longest', label: t('Longest first') },
          { value: 'worst', label: t('Most failures first') },
          { value: 'name', label: t('By name') },
        ]}
        onChange={(order) => change({ order })}
      />
      <span className={styles.gap} />
      <Button size="sm" icon={FileUp} onClick={() => void importRun()}>
        {t('Open results file…')}
      </Button>
    </div>
  );
}
