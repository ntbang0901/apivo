import { useState } from 'react';
import type { RunBeyond } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { NumberField } from '@/ui/TextField';
import { changeConfig, useRunTab } from '../tab';
import { DataFile } from './DataFile';
import { Choice } from './Options';

const NONE = 'none';
const FILE = 'file';

/** Mỗi vòng lấy dữ liệu ở đâu, chạy mấy vòng, và hết dòng thì làm gì. */
export function RunData({ tab }: { tab: string }) {
  const { config } = useRunTab(tab);
  const sources = contributions('runSources');
  const used = sources.find((source) => source.uses(config))?.id ?? (config.data ? FILE : null);
  // Vừa đổi sang một nơi nhưng chưa chọn gì ở đó thì cấu hình chưa nói được.
  const [wanted, setWanted] = useState(NONE);
  const [rows, setRows] = useState<number | null>(null);
  const mode = used ?? wanted;
  const source = sources.find(({ id }) => id === mode);
  const change = (patch: Parameters<typeof changeConfig>[1]) => changeConfig(tab, patch);
  const pick = (next: string) => {
    setWanted(next);
    setRows(null);
    change({ data: '', rows: null });
  };
  const { iterations, beyond } = config;
  const known = mode === NONE ? null : rows;
  return (
    <>
      <Choice
        label={t('Dữ liệu cho từng vòng')}
        value={mode}
        options={[
          { value: NONE, label: t('Không dùng') },
          { value: FILE, label: t('File CSV hoặc JSON') },
          ...sources.map(({ id, title }) => ({ value: id, label: title() })),
        ]}
        onChange={pick}
      />
      {mode === FILE && <DataFile tab={tab} onRows={setRows} />}
      {source && <source.component config={config} change={change} onRows={setRows} />}
      <NumberField
        label={t('Số vòng')}
        value={iterations}
        min={1}
        max={1_000_000}
        placeholder={formatNumber(known ?? 1)}
        hint={known ? lapsHint(known, iterations, beyond) : undefined}
        onChange={(count) => change({ iterations: count })}
      />
      {known !== null && iterations !== null && iterations > known && (
        <Choice
          label={t('Vòng nhiều hơn số dòng')}
          value={beyond}
          options={[
            { value: 'last', label: t('Dùng lại dòng cuối') },
            { value: 'loop', label: t('Quay lại dòng đầu') },
            { value: 'stop', label: t('Dừng khi hết dòng') },
          ]}
          onChange={(beyond) => change({ beyond })}
        />
      )}
    </>
  );
}

/** Nói rõ số vòng sẽ chạy, vì nó đến từ cả ô này lẫn dữ liệu. */
export function lapsHint(rows: number, iterations: number | null, beyond: RunBeyond): string {
  if (iterations !== null && iterations < rows) {
    return t('Chỉ dùng {count} dòng đầu trong {total} dòng.', { count: iterations, total: rows });
  }
  if (iterations === null || iterations === rows || beyond === 'stop') {
    return t('Chạy {count} vòng, mỗi vòng một dòng.', { count: rows });
  }
  return beyond === 'loop'
    ? t('Dữ liệu có {total} dòng, hết thì quay lại dòng đầu.', { total: rows })
    : t('Dữ liệu có {total} dòng, các vòng sau đó dùng lại dòng cuối.', { total: rows });
}
