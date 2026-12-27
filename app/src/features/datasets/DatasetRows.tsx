import { ExternalLink, FilePlus2, Plus } from 'lucide-react';
import { useEffect } from 'react';
import { useShallow } from 'zustand/shallow';
import type { DatasetDoc, RunConfig, RunRows, RunRowsPreview } from '@/engine/api';
import { call } from '@/engine/client';
import { useRefreshed } from '@/features/parts/useLoaded';
import { formatNumber, sentence, t } from '@/i18n';
import { openDoc, useDocs } from '@/state/docs';
import { useTree } from '@/state/tree';
import { useActiveEnvironment } from '@/state/variables';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Select } from '@/ui/Select';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';
import { addSource } from './AddSourceDialog';
import { openDataset, pickDataFile } from './actions';
import styles from './DatasetRows.module.css';
import { countPlaceholders } from './sql';

interface Props {
  config: RunConfig;
  change: (patch: Partial<RunConfig>) => void;
  onRows: (rows: number | null) => void;
}

/** ID của dataset và của phần được chọn, ghép thành giá trị của một mục. */
const keyOf = (dataset: string, part: string) => JSON.stringify([dataset, part]);

const partOf = (doc: DatasetDoc | undefined, wanted: string) =>
  doc?.views.find(({ id, name }) => id === wanted || name === wanted) ??
  doc?.sources.find(({ id, name }) => id === wanted || name === wanted);

/** Chọn view hay nguồn của dataset làm dữ liệu cho các vòng chạy. */
export function DatasetRows({ config, change, onRows }: Props) {
  const ids = useTree((state) => state.datasets);
  useEffect(() => {
    for (const id of ids) void openDoc(id);
  }, [ids]);
  const docs = useDocs(
    useShallow(({ docs }) => ids.map((id) => docs[id]?.doc as DatasetDoc | undefined)),
  );
  const datasets = ids.flatMap((id, at) => (docs[at] ? [{ id, doc: docs[at] }] : []));
  const rows = config.rows ?? null;
  const doc = datasets.find(({ id }) => id === rows?.dataset)?.doc;
  const part = rows ? partOf(doc, rows.view) : undefined;
  const query = part && 'query' in part ? part.query : '';
  const wanted = countPlaceholders(query);
  const lacks = (rows?.params?.length ?? 0) < wanted;

  const choose = (dataset: string, view: string) => change({ rows: { dataset, view, params: [] } });
  const add = async (into: string | null) => {
    const path = await pickDataFile();
    if (!path) return;
    const added = await addSource({ path, dataset: into, dropped: false, stay: true });
    if (!added) return;
    choose(added.dataset, added.part);
    toast(into ? t('Đã thêm file vào dataset') : t('Đã tạo dataset từ file'), {
      kind: 'ok',
      action: { label: t('Mở'), run: () => openDataset(added.dataset) },
    });
  };
  const options = datasets.flatMap(({ id, doc }) => [
    ...doc.views.map((view) => ({
      value: keyOf(id, view.id),
      label: `${namedOr(doc.name)} / ${view.name}`,
    })),
    ...doc.sources.map((source) => ({
      value: keyOf(id, source.id),
      label: t('{name}, mọi dòng', { name: `${namedOr(doc.name)} / ${source.name}` }),
    })),
  ]);
  const chosen = rows ? keyOf(rows.dataset, part?.id ?? rows.view) : '';
  if (rows && !options.some(({ value }) => value === chosen)) {
    options.unshift({ value: chosen, label: t('View đã chọn không còn') });
  }

  return (
    <div className={styles.rows}>
      {options.length > 0 && (
        <Select
          label={t('View làm dữ liệu')}
          value={chosen}
          display={chosen ? undefined : t('Chọn view hoặc nguồn…')}
          options={options}
          onChange={(value) => {
            const [dataset, view] = JSON.parse(value) as [string, string];
            choose(dataset, view);
          }}
        />
      )}
      {rows &&
        Array.from({ length: wanted }, (_, at) => (
          <TextField
            key={at}
            label={t('Tham số {number}', { number: at + 1 })}
            mono
            value={rows.params?.[at] ?? ''}
            onChange={(value) => {
              const params = Array.from({ length: wanted }, (_, i) => rows.params?.[i] ?? '');
              params[at] = value;
              change({ rows: { ...rows, params } });
            }}
          />
        ))}
      {rows && lacks && (
        <p className={styles.note}>{t('Điền tham số thì các dòng dữ liệu hiện ở đây.')}</p>
      )}
      {rows && !lacks && <Preview key={chosen} rows={rows} doc={doc} onRows={onRows} />}
      <div className={styles.actions}>
        {rows && doc && (
          <Button
            size="sm"
            icon={ExternalLink}
            onClick={() =>
              openDataset(
                rows.dataset,
                part && { kind: 'query' in part ? 'view' : 'source', id: part.id },
              )
            }
          >
            {t('Mở dataset')}
          </Button>
        )}
        <Button size="sm" icon={FilePlus2} onClick={() => void add(null)}>
          {t('Thêm file…')}
        </Button>
        {rows && doc && (
          <Button size="sm" icon={Plus} onClick={() => void add(rows.dataset)}>
            {t('Thêm file vào dataset này')}
          </Button>
        )}
      </div>
    </div>
  );
}

function Preview({
  rows,
  doc,
  onRows,
}: {
  rows: RunRows;
  /** Bản đang sửa: bấm chạy thì nó được lưu trước, nên đây mới là thứ sẽ chạy. */
  doc: DatasetDoc | undefined;
  onRows: (rows: number | null) => void;
}) {
  const environment = useActiveEnvironment();
  const key = JSON.stringify([rows, doc, environment]);
  const { value, problem, isSlow } = useRefreshed(
    key,
    () =>
      call('dataset.preview', {
        from: rows,
        ...(doc ? { doc } : {}),
        ...(environment ? { environment } : {}),
      }),
    300,
  );
  const total = value?.total ?? null;
  useEffect(() => onRows(total), [total, onRows]);
  if (problem) {
    return (
      <p role="alert" className={styles.problem}>
        {sentence(problem)}
      </p>
    );
  }
  return (
    <>
      {isSlow && <p className={styles.note}>{t('Đang đọc dữ liệu…')}</p>}
      {value && <Table data={value} />}
    </>
  );
}

function Table({ data: { columns, rows, total } }: { data: RunRowsPreview }) {
  return (
    <>
      {/* Lưới tính chiều cao thiếu mất thanh cuộn ngang, nên khung cuộn phải nằm trong một khối. */}
      <div>
        {/* biome-ignore lint/a11y/noNoninteractiveTabindex: bảng cuộn được thì bàn phím phải tới được */}
        <section className={styles.scroll} aria-label={t('Vài dòng đầu của view')} tabIndex={0}>
          <table className={styles.table}>
            <thead>
              <tr>
                {columns.map((name) => (
                  <th key={name} scope="col">
                    {name}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((row, at) => (
                <tr key={at}>
                  {columns.map((name, column) => (
                    <td key={name} title={row[column]}>
                      {row[column]}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      </div>
      <p className={styles.note}>
        {t('{rows} dòng, {columns} cột', { rows: formatNumber(total), columns: columns.length })}
      </p>
    </>
  );
}
