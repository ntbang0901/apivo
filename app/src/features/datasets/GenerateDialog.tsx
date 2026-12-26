import { Plus, X } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import type { DatasetFormat, DatasetGenerated, GeneratedData, SourceDoc } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { platform } from '@/platform';
import { docOf, openDoc } from '@/state/docs';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import { toastError } from '@/ui/toast';
import styles from './AddSourceDialog.module.css';
import { createDataset, freeSourceName, namesIn, openDataset } from './actions';
import { FORMATS, tellWritten } from './formats';
import own from './GenerateDialog.module.css';
import { change } from './parts';
import { presets } from './presets';

const MOST = 1_000_000;

/** `dataset` là `null` thì tạo dataset mới. */
export const openGenerate = (dataset: string | null) =>
  openDialog<void>((close) => <GenerateDialog dataset={dataset} close={close} />);

function GenerateDialog({ dataset, close }: { dataset: string | null; close: () => void }) {
  const [first] = presets();
  const [name, setName] = useState(first?.name ?? '');
  const [columns, setColumns] = useState<DatasetGenerated[]>(first?.columns ?? []);
  const [rows, setRows] = useState('1000');
  const [seed, setSeed] = useState(() => String(Math.floor(Math.random() * 1_000_000)));
  const [data, setData] = useState<GeneratedData | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [format, setFormat] = useState<DatasetFormat>('csv');
  const [busy, setBusy] = useState(false);
  /** Để hủy được khi đang sinh dở cả triệu dòng. */
  const [job] = useState(() => crypto.randomUUID());
  const cancelled = useRef(false);
  const count = Number(rows);
  const counted = Number.isInteger(count) && count > 0 && count <= MOST;
  const request = { columns, rows: counted ? count : 1, seed: Number(seed) >>> 0 };

  const asked = JSON.stringify(request);
  useEffect(() => {
    let stale = false;
    const timer = setTimeout(() => {
      call('dataset.generate', JSON.parse(asked) as typeof request).then(
        (made) => {
          if (stale) return;
          setData(made);
          setProblem(null);
        },
        (error) => !stale && setProblem(errorMessage(error)),
      );
    }, 250);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [asked]);

  const cancel = () => {
    cancelled.current = true;
    if (busy) void call('dataset.cancel', { job }).catch(() => {});
    close();
  };
  /** Câu INSERT là để nạp vào CSDL khác, nên thành file ở ngoài chứ không thành nguồn. */
  const saveSql = async () => {
    const to = await platform.pickSavePath({
      title: t('Lưu câu INSERT'),
      name: `${name.trim()}.sql`,
    });
    if (!to) return;
    const made = await call('dataset.generate', { ...request, to, job });
    if (cancelled.current) return;
    tellWritten(made.rows, to);
    close();
  };
  const submit = async () => {
    setBusy(true);
    try {
      if (format === 'sql') return await saveSql();
      const wanted = `${name.trim()}.${format}`;
      const made = await call('dataset.generate', { ...request, name: wanted, job });
      if (cancelled.current) return;
      if (dataset) await openDoc(dataset);
      const doc = dataset ? docOf(dataset)?.doc : undefined;
      const taken = doc?.kind === 'dataset' ? namesIn(doc) : [];
      const source: SourceDoc = {
        id: crypto.randomUUID(),
        name: freeSourceName(name.trim(), taken),
        kind: 'file',
        path: made.path ?? '',
      };
      if (!dataset) {
        if (await createDataset(name.trim(), source, [], true)) close();
      } else if (await change(dataset, ({ sources }) => ({ sources: [...sources, source] }))) {
        openDataset(dataset, { kind: 'source', id: source.id });
        close();
      }
    } catch (error) {
      if (!cancelled.current) toastError(t('Chưa sinh được dữ liệu'), error);
    } finally {
      setBusy(false);
    }
  };
  const set = (at: number, next: Partial<DatasetGenerated>) =>
    setColumns(columns.map((one, index) => (index === at ? { ...one, ...next } : one)));

  return (
    <Dialog
      title={t('Sinh dữ liệu thử')}
      size="lg"
      steady
      busy={busy}
      onClose={cancel}
      onSubmit={() => void submit()}
      submitLabel={
        format === 'sql'
          ? t('Lưu ra file…')
          : t('Sinh {count} dòng', { count: formatNumber(counted ? count : 0) })
      }
      submitDisabled={!counted || !name.trim() || problem !== null}
    >
      <div className={own.presets}>
        <span>{t('Bộ mẫu§dữ liệu')}</span>
        {presets().map((preset) => (
          <Button
            key={preset.name}
            size="sm"
            aria-pressed={preset.name === name}
            onClick={() => {
              setName(preset.name);
              setColumns(preset.columns);
            }}
          >
            {preset.title}
          </Button>
        ))}
      </div>
      <div className={styles.names}>
        <TextField label={t('Tên')} mono value={name} onChange={setName} />
        <Field
          id="generate-format"
          label={t('Dạng file')}
          hint={
            format === 'sql'
              ? t('Câu INSERT để nạp vào CSDL khác, ghi ra file bạn chọn.')
              : t('File nằm trong datasets/files và thành một nguồn.')
          }
        >
          <Select
            id="generate-format"
            label={t('Dạng file')}
            value={format}
            options={FORMATS}
            onChange={setFormat}
          />
        </Field>
        <TextField
          label={t('Số dòng')}
          type="number"
          min={1}
          max={MOST}
          value={rows}
          onChange={setRows}
          error={counted ? null : t('Từ 1 tới 1.000.000 dòng')}
        />
        <TextField
          label={t('Số khởi đầu')}
          hint={t('Cùng số này thì ra cùng dữ liệu.')}
          type="number"
          min={0}
          value={seed}
          onChange={setSeed}
        />
      </div>
      <div className={own.columns}>
        {columns.map((column, at) => (
          <div key={at} className={own.column}>
            <TextField
              label={t('Tên cột {number}', { number: at + 1 })}
              showLabel={false}
              size="sm"
              mono
              value={column.name}
              onChange={(next) => set(at, { name: next })}
            />
            <TextField
              label={t('Giá trị của cột {number}', { number: at + 1 })}
              showLabel={false}
              size="sm"
              mono
              value={column.value}
              onChange={(value) => set(at, { value })}
            />
            <IconButton
              label={t('Bỏ cột {number}', { number: at + 1 })}
              icon={X}
              size="sm"
              disabled={columns.length === 1}
              onClick={() => setColumns(columns.filter((_, index) => index !== at))}
            />
          </div>
        ))}
        <Button
          size="sm"
          icon={Plus}
          onClick={() => setColumns([...columns, { name: `cot_${columns.length + 1}`, value: '' }])}
        >
          {t('Thêm cột')}
        </Button>
        <p className={styles.note}>
          {t('Giá trị là chữ, biến động như {sample}, hoặc {row} cho số thứ tự dòng.', {
            sample: '{{$randomFullName}}',
            row: '{{$row}}',
          })}
        </p>
      </div>
      {problem && <Banner kind="error">{problem}</Banner>}
      {data && !problem && (
        <section className={styles.preview} aria-label={t('Xem trước')}>
          <table>
            <thead>
              <tr>
                {columns.map((column, at) => (
                  <th key={at}>{column.name}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {data.preview.map((row, at) => (
                <tr key={at}>
                  {row.map((cell, column) => (
                    <td key={column}>{String(cell ?? '')}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
    </Dialog>
  );
}
