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
        label={t('Tìm lần chạy')}
        value={wanted.query}
        onChange={(query) => change({ query })}
        className={styles.search}
      />
      {withCollection && collections.length > 1 && (
        <Select
          size="sm"
          label={t('Collection')}
          value={wanted.collection}
          options={[
            { value: '', label: t('Mọi collection') },
            ...collections.map(({ id, name }) => ({ value: id, label: name })),
          ]}
          onChange={(collection) => change({ collection })}
        />
      )}
      {environments.length > 0 && (
        <Select
          size="sm"
          label={t('Môi trường§một cái')}
          value={wanted.environment}
          options={[
            { value: '', label: t('Mọi môi trường') },
            ...environments.map((name) => ({ value: name, label: name })),
          ]}
          onChange={(environment) => change({ environment })}
        />
      )}
      <Select<Verdict>
        size="sm"
        label={t('Kết quả§của một lần chạy')}
        value={wanted.verdict}
        options={[
          { value: 'all', label: t('Mọi kết quả') },
          { value: 'good', label: t('Đạt hết') },
          { value: 'bad', label: t('Có hỏng') },
          { value: 'cut', label: t('Chưa chạy hết') },
        ]}
        onChange={(verdict) => change({ verdict })}
      />
      {sources.length > 1 && (
        <Select<RunSource | ''>
          size="sm"
          label={t('Nguồn')}
          value={wanted.source}
          options={[
            { value: '', label: t('Mọi nguồn') },
            ...sources.map((value) => ({ value, label: sourceName(value) })),
          ]}
          onChange={(source) => change({ source })}
        />
      )}
      <Select<Order>
        size="sm"
        label={t('Thứ tự')}
        value={wanted.order}
        options={[
          { value: 'newest', label: t('Mới nhất trước') },
          { value: 'oldest', label: t('Cũ nhất trước') },
          { value: 'longest', label: t('Chạy lâu nhất trước') },
          { value: 'worst', label: t('Hỏng nhiều nhất trước') },
          { value: 'name', label: t('Theo tên') },
        ]}
        onChange={(order) => change({ order })}
      />
      <span className={styles.gap} />
      <Button size="sm" icon={FileUp} onClick={() => void importRun()}>
        {t('Mở file kết quả…')}
      </Button>
    </div>
  );
}
