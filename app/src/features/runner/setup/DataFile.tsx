import { FileSpreadsheet, RefreshCw, X } from 'lucide-react';
import { useState } from 'react';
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
import { NumberField } from '@/ui/TextField';
import { changeConfig, useRunTab } from '../tab';
import styles from './DataFile.module.css';

/** Đủ để nhận ra file, xem hết thì mở bảng riêng. */
const PREVIEW = 3;

/** File CSV hay JSON, mỗi dòng cho một vòng, và số vòng sẽ chạy. */
export function DataFile({ tab }: { tab: string }) {
  const { config } = useRunTab(tab);
  const { data: path, iterations } = config;
  const [reads, setReads] = useState(0);
  const { value, problem } = useLoaded(path ? `${reads} ${path}` : null, () =>
    call('run.data', { path }),
  );
  const choose = () =>
    attempt(t('Không dùng được file này'), async () => {
      const [picked] = await platform.pickFiles({
        title: t('Chọn file dữ liệu'),
        start: useSession.getState().workspace?.path,
        types: [{ name: 'CSV, JSON', extensions: ['csv', 'tsv', 'json', 'txt'] }],
      });
      if (!picked) return;
      // Đọc thử trước, để file hỏng không thay mất file đang dùng.
      const data = await call('run.data', { path: picked });
      changeConfig(tab, { data: data.path });
    });
  return (
    <>
      <div className={styles.file}>
        <span className={styles.label}>{t('File dữ liệu')}</span>
        {path ? (
          <div className={styles.chosen}>
            <FileSpreadsheet size={14} aria-hidden className={styles.icon} />
            <button
              type="button"
              className={styles.path}
              title={path}
              onClick={() => void choose()}
            >
              {path}
            </button>
            <IconButton
              label={t('Đọc lại file')}
              icon={RefreshCw}
              size="sm"
              onClick={() => setReads(reads + 1)}
            />
            <IconButton
              label={t('Bỏ file dữ liệu')}
              icon={X}
              size="sm"
              onClick={() => changeConfig(tab, { data: '' })}
            />
          </div>
        ) : (
          <Button icon={FileSpreadsheet} onClick={() => void choose()}>
            {t('Chọn file CSV hoặc JSON…')}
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
              '{count} dòng có số ô khác số cột, đầu tiên là dòng {first}. Ô thừa bị bỏ, ô thiếu thì không có biến.',
              value.uneven,
            )}
          </p>
        )}
        {value && <Preview data={value} />}
      </div>
      <NumberField
        label={t('Số vòng')}
        value={iterations}
        min={1}
        max={1_000_000}
        placeholder={String(value?.total ?? 1)}
        hint={value ? lapsHint(value.total, iterations) : undefined}
        onChange={(count) => changeConfig(tab, { iterations: count })}
      />
    </>
  );
}

/** Nói rõ số vòng sẽ chạy, vì nó đến từ cả ô này lẫn file. */
export function lapsHint(rows: number, iterations: number | null): string {
  if (iterations === null || iterations === rows) {
    return t('Chạy {count} vòng, mỗi vòng một dòng của file.', { count: rows });
  }
  return iterations < rows
    ? t('Chỉ dùng {count} dòng đầu trong {total} dòng của file.', {
        count: iterations,
        total: rows,
      })
    : t('File có {total} dòng, các vòng sau đó dùng lại dòng cuối.', { total: rows });
}

function Preview({ data }: { data: RunData }) {
  const { columns, rows, total } = data;
  return (
    <>
      <Table data={{ ...data, rows: rows.slice(0, PREVIEW) }} />
      <div className={styles.more}>
        {t('{rows} dòng, {columns} cột', { rows: total, columns: columns.length })}
        {(total > PREVIEW || columns.length > 3) && (
          <Button
            size="sm"
            variant="ghost"
            onClick={() =>
              void openDialog((close) => <Whole data={data} onClose={() => close()} />)
            }
          >
            {t('Xem cả bảng')}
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
      title={t('File dữ liệu')}
      description={
        rows.length < total
          ? t('{path}, {count} dòng đầu trong {total} dòng', { path, count: rows.length, total })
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
    // biome-ignore lint/a11y/noNoninteractiveTabindex: bảng cuộn được thì bàn phím phải tới được
    <section className={styles.scroll} aria-label={t('Các dòng của file')} tabIndex={0}>
      <table className={styles.table}>
        <thead>
          <tr>
            <th scope="col">{t('Vòng')}</th>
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
