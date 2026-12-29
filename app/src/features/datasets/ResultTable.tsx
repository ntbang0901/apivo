import { Download } from 'lucide-react';
import { type ReactNode, useMemo } from 'react';
import { call } from '@/engine/client';
import { formatNumber, sentence, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { Button } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { BusyLine } from '@/ui/Spinner';
import { type TableSource, VirtualTable } from '../parts/table/VirtualTable';
import { exportResult } from './actions';
import { FORMATS } from './formats';
import styles from './ResultTable.module.css';
import { cancelRun } from './run';
import { markTruncated, type Run, rowsOf } from './state';

const cellText = (value: unknown): string | null =>
  value === null ? null : typeof value === 'object' ? JSON.stringify(value) : String(value);

function sourceOf(key: string, result: string, columns: { name: string }[]): TableSource {
  const row = (index: number) => call('dataset.row', { result, index });
  return {
    key: result,
    load: async (from, count, order) => {
      const page = await call('dataset.rows', { result, from, count, ...order });
      if (page.truncated) markTruncated(key, result);
      return page;
    },
    row: async (index) => (await row(index)).map(cellText),
    json: async (index) => {
      const cells = await row(index);
      return JSON.stringify(Object.fromEntries(columns.map(({ name }, at) => [name, cells[at]])));
    },
  };
}

interface Props {
  runKey: string;
  run: Run;
  /** The suggested name of the exported file. */
  name: string;
  /** Shown in place of the table while the query has no rows. */
  meanwhile?: ReactNode;
}

export function ResultTable({ runKey, run, name, meanwhile }: Props) {
  const { running, trouble, loading } = run;
  const shown = rowsOf(run);
  const { result, columns } = shown ?? {};
  const source = useMemo(
    () => result && columns && sourceOf(runKey, result, columns),
    [runKey, result, columns],
  );
  return (
    <div className={styles.result}>
      <div className={styles.status}>
        {running ? (
          <BusyLine
            size={14}
            actions={
              <Button size="sm" onClick={() => cancelRun(runKey)}>
                {t('Stop')}
              </Button>
            }
          >
            {loading
              ? t('Loading {source}: {done} of {total}', {
                  source: loading.source,
                  done: formatBytes(loading.done),
                  total: formatBytes(loading.total),
                })
              : run.rows
                ? t('Running, {count} {count:row|rows} so far', { count: formatNumber(run.rows) })
                : t('Running…')}
          </BusyLine>
        ) : (
          run.result &&
          run.elapsed !== undefined && (
            <span role="status">
              {t('Ran in {ms} ms', { ms: formatNumber(Math.round(run.elapsed)) })}
            </span>
          )
        )}
      </div>
      {trouble && (
        <Banner kind={trouble.kind === 'stopped' ? 'info' : 'error'}>
          {trouble.kind === 'stopped' ? t('The query was stopped.') : sentence(trouble.message)}
        </Banner>
      )}
      {!running && run.truncated && (
        <Banner kind="info">
          {t('The table keeps only the first million rows. Exporting writes all of them.')}
        </Banner>
      )}
      {!source && meanwhile}
      {source && (
        <VirtualTable
          key={result}
          source={source}
          grown={shown?.rows ?? 0}
          tools={
            <Menu
              align="end"
              items={FORMATS.map(({ value, label }) => ({
                label,
                onSelect: () => result && void exportResult(result, name, value),
              }))}
            >
              <Button size="sm" icon={Download} disabled={running}>
                {t('Export…')}
              </Button>
            </Menu>
          }
        />
      )}
    </div>
  );
}
