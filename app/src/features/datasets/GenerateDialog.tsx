import { Plus, X } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { DatasetGenerated, GeneratedData, SourceDoc } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { docOf, openDoc } from '@/state/docs';
import { Button, IconButton } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { toastError } from '@/ui/toast';
import styles from './AddSourceDialog.module.css';
import { change, createDataset, freeSourceName, openDataset } from './actions';
import own from './GenerateDialog.module.css';

const MOST = 1_000_000;

/** Bộ cột có sẵn, để sinh được ngay mà chưa cần biết cú pháp. */
const presets = () => [
  {
    name: 'khach_hang',
    title: t('Khách hàng'),
    columns: [
      { name: 'id', value: 'KH{{$row}}' },
      { name: 'ten', value: '{{$randomFullName}}' },
      { name: 'email', value: '{{$randomExampleEmail}}' },
      { name: 'thanh_pho', value: '{{$randomCity}}' },
      { name: 'dien_thoai', value: '{{$randomPhoneNumber}}' },
      { name: 'diem', value: '{{$randomInt}}' },
    ],
  },
  {
    name: 'don_hang',
    title: t('Đơn hàng'),
    columns: [
      { name: 'ma_don', value: 'DH{{$row}}' },
      { name: 'khach', value: 'KH{{$randomInt}}' },
      { name: 'san_pham', value: '{{$randomProduct}}' },
      { name: 'so_tien', value: '{{$randomPrice}}' },
      { name: 'ngay', value: '{{$randomDateRecent}}' },
    ],
  },
  {
    name: 'tai_khoan',
    title: t('Tài khoản'),
    columns: [
      { name: 'ten_dang_nhap', value: '{{$randomUserName}}' },
      { name: 'mat_khau', value: '{{$randomPassword}}' },
      { name: 'email', value: '{{$randomExampleEmail}}' },
      { name: 'hoat_dong', value: '{{$randomBoolean}}' },
    ],
  },
];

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
  const [busy, setBusy] = useState(false);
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

  const submit = async () => {
    setBusy(true);
    try {
      const made = await call('dataset.generate', { ...request, name: `${name.trim()}.csv` });
      if (dataset) await openDoc(dataset);
      const doc = dataset ? docOf(dataset)?.doc : undefined;
      const taken = doc?.kind === 'dataset' ? doc.sources.map((source) => source.name) : [];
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
      toastError(t('Chưa sinh được dữ liệu'), error);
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
      onClose={close}
      onSubmit={() => void submit()}
      submitLabel={t('Sinh {count} dòng', { count: formatNumber(counted ? count : 0) })}
      submitDisabled={!counted || !name.trim() || problem !== null}
    >
      <div className={own.presets}>
        <span>{t('Bộ mẫu')}</span>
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
