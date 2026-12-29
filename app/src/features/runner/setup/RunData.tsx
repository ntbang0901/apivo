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

/** Where each iteration takes data, how many iterations, and what happens when rows run out. */
export function RunData({ tab }: { tab: string }) {
  const { config } = useRunTab(tab);
  const sources = contributions('runSources');
  const used = sources.find((source) => source.uses(config))?.id ?? (config.data ? FILE : null);
  // Just switched to a source with nothing chosen yet, so the configuration cannot say.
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
        label={t('Data for each iteration')}
        value={mode}
        options={[
          { value: NONE, label: t('Not used') },
          { value: FILE, label: t('CSV or JSON file') },
          ...sources.map(({ id, title }) => ({ value: id, label: title() })),
        ]}
        onChange={pick}
      />
      {mode === FILE && <DataFile tab={tab} onRows={setRows} />}
      {source && <source.component config={config} change={change} onRows={setRows} />}
      <NumberField
        label={t('Iterations')}
        value={iterations}
        min={1}
        max={1_000_000}
        placeholder={formatNumber(known ?? 1)}
        hint={known ? lapsHint(known, iterations, beyond) : undefined}
        onChange={(count) => change({ iterations: count })}
      />
      {known !== null && iterations !== null && iterations > known && (
        <Choice
          label={t('More iterations than rows')}
          value={beyond}
          options={[
            { value: 'last', label: t('Reuse the last row') },
            { value: 'loop', label: t('Back to the first row') },
            { value: 'stop', label: t('Stop when rows run out') },
          ]}
          onChange={(beyond) => change({ beyond })}
        />
      )}
    </>
  );
}

/** States how many iterations will run, since it comes from both this field and the data. */
export function lapsHint(rows: number, iterations: number | null, beyond: RunBeyond): string {
  if (iterations !== null && iterations < rows) {
    return t('Uses only the first {count} of {total} rows.', { count: iterations, total: rows });
  }
  if (iterations === null || iterations === rows || beyond === 'stop') {
    return t('Runs {count} {count:iteration|iterations}, one per row.', { count: rows });
  }
  return beyond === 'loop'
    ? t('The data has {total} {total:row|rows}, then starts over from the first one.', {
        total: rows,
      })
    : t('The data has {total} {total:row|rows}, later iterations reuse the last one.', {
        total: rows,
      });
}
