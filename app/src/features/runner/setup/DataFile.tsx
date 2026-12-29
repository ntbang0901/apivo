import { FileSpreadsheet, RefreshCw, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { JsonValue, RunData } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { useLoaded } from '@/features/parts/useLoaded';
import { sentence, t } from '@/i18n';
import { platform } from '@/platform';
import { useSession } from '@/state/session';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { changeConfig, useRunTab } from '../tab';
import styles from './DataFile.module.css';

/** Enough to recognize the file; the full view opens in its own table. */
const PREVIEW = 3;

/** A CSV or JSON file, one row per iteration. */
export function DataFile({ tab, onRows }: { tab: string; onRows: (rows: number | null) => void }) {
  const { data: path } = useRunTab(tab).config;
  const [reads, setReads] = useState(0);
  const { value, problem } = useLoaded(path ? `${reads} ${path}` : null, () =>
    call('run.data', { path }),
  );
  const total = value?.total ?? null;
  useEffect(() => onRows(total), [total, onRows]);
  const choose = () =>
    attempt(t("Can't use this file"), async () => {
      const [picked] = await platform.pickFiles({
        title: t('Choose a data file'),
        start: useSession.getState().workspace?.path,
        types: [{ name: 'CSV, JSON', extensions: ['csv', 'tsv', 'json', 'txt'] }],
      });
      if (!picked) return;
      // Reads it first, so a broken file does not replace the one in use.
      const data = await call('run.data', { path: picked });
      changeConfig(tab, { data: data.path });
    });
  return (
    <div className={styles.file}>
      {path ? (
        <div className={styles.chosen}>
          <FileSpreadsheet size={14} aria-hidden className={styles.icon} />
          <button type="button" className={styles.path} title={path} onClick={() => void choose()}>
            {path}
          </button>
          <IconButton
            label={t('Read the file again')}
            icon={RefreshCw}
            size="sm"
            onClick={() => setReads(reads + 1)}
          />
          <IconButton
            label={t('Remove the data file')}
            icon={X}
            size="sm"
            onClick={() => changeConfig(tab, { data: '' })}
          />
        </div>
      ) : (
        <Button icon={FileSpreadsheet} onClick={() => void choose()}>
          {t('Choose a CSV or JSON file…')}
        </Button>
      )}
      {problem && (
        <p role="alert" className={styles.problem}>
          {sentence(problem)}
        </p>
      )}
      {value?.uneven && (
        <p role="status" className={styles.warning}>
          {t(
            "{count} {count:line has|lines have} a different number of cells than the header, starting with line {first}. Extra cells are dropped, and missing cells don't become variables.",
            value.uneven,
          )}
        </p>
      )}
      {value && <Preview data={value} />}
    </div>
  );
}

function Preview({ data }: { data: RunData }) {
  const { columns, rows, total } = data;
  return (
    <>
      <Table data={{ ...data, rows: rows.slice(0, PREVIEW) }} />
      <div className={styles.more}>
        {t('{rows} {rows:row|rows}, {columns} {columns:column|columns}', {
          rows: total,
          columns: columns.length,
        })}
        {(total > PREVIEW || columns.length > 3) && (
          <Button
            size="sm"
            variant="ghost"
            onClick={() =>
              void openDialog((close) => <Whole data={data} onClose={() => close()} />)
            }
          >
            {t('Show the whole table')}
          </Button>
        )}
      </div>
    </>
  );
}

function Whole({ data, onClose }: { data: RunData; onClose: () => void }) {
  const { path, rows, total } = data;
  return (
    <Dialog
      title={t('Data file')}
      description={
        rows.length < total
          ? t('{path}, first {count} of {total} rows', { path, count: rows.length, total })
          : path
      }
      size="lg"
      flush
      onClose={onClose}
    >
      <Table data={data} />
    </Dialog>
  );
}

const textOf = (value: JsonValue | null) =>
  typeof value === 'string' ? value : value === null ? '' : JSON.stringify(value);

function Table({ data: { columns, rows } }: { data: RunData }) {
  return (
    // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrollable table has to be reachable by keyboard
    <section className={styles.scroll} aria-label={t('Rows of the file')} tabIndex={0}>
      <table className={styles.table}>
        <thead>
          <tr>
            <th scope="col">{t('Iteration')}</th>
            {columns.map((name) => (
              <th key={name} scope="col">
                {name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, index) => (
            <tr key={index}>
              <td>{index + 1}</td>
              {columns.map((name, column) => (
                <td key={name} title={textOf(row[column] ?? null)}>
                  {textOf(row[column] ?? null)}
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
