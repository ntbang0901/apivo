import { useEffect, useState } from 'react';
import type { ColumnKind, DatasetLook, ReadOptions, SourceDoc, ViewDoc } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { docOf } from '@/state/docs';
import { useSession } from '@/state/session';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { toastError } from '@/ui/toast';
import styles from './AddSourceDialog.module.css';
import {
  COPIED,
  change,
  createDataset,
  freeSourceName,
  freeViewName,
  namesIn,
  openDataset,
} from './actions';
import { PreviewTable } from './PreviewTable';
import { inWorkspace } from './paths';
import { ReadOptionFields } from './ReadOptionFields';
import { sqlName } from './sql';

interface Props {
  /** File trên máy, hoặc bản tạm của file vừa thả vào. */
  path: string;
  /** `null` là tạo dataset mới. */
  dataset: string | null;
  /** File thả vào không có đường dẫn để trỏ tới, nên chỉ chép được. */
  dropped: boolean;
  /** Ở lại chỗ đang đứng thay vì mở dataset, và thêm một view lấy mọi dòng của nguồn mới. */
  stay?: boolean;
  close: (added?: Added) => void;
}

export interface Added {
  dataset: string;
  /** Nguồn hoặc view vừa thêm, dùng làm dữ liệu được ngay. */
  part: string;
}

export const addSource = (props: Omit<Props, 'close'>) =>
  openDialog<Added | undefined>((close) => <AddSourceDialog {...props} close={close} />);

const baseName = (path: string) => path.split(/[/\\]/).pop() ?? path;

/** Tên đã có trong dataset sắp nhận file, để tên mới không trùng. */
function takenIn(dataset: string | null): string[] {
  const doc = dataset ? docOf(dataset)?.doc : undefined;
  return doc?.kind === 'dataset' ? namesIn(doc) : [];
}

function AddSourceDialog({ path, dataset, dropped, stay = false, close }: Props) {
  const [taken] = useState(() => takenIn(dataset));
  const root = useSession(({ workspace }) => workspace?.path ?? '');
  const relative = inWorkspace(root, path);
  const inside = relative !== null;
  const [options, setOptions] = useState<ReadOptions>({});
  const [look, setLook] = useState<DatasetLook | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [name, setName] = useState(() => freeSourceName(baseName(path), taken));
  const [title, setTitle] = useState(() => baseName(path).replace(/\.[^.]*$/, ''));
  const [chosen, setChosen] = useState<boolean | null>(null);
  const [busy, setBusy] = useState(false);
  const copy = dropped || (!inside && (chosen ?? (look ? look.size < COPIED : true)));

  useEffect(() => {
    let stale = false;
    call('dataset.look', { path, options }).then(
      (found) => {
        if (stale) return;
        setLook(found);
        setProblem(null);
      },
      (error) => !stale && setProblem(errorMessage(error)),
    );
    return () => {
      stale = true;
    };
  }, [path, options]);

  const clash = taken.some((other) => other.toLowerCase() === name.trim().toLowerCase());
  const submit = async () => {
    setBusy(true);
    try {
      let stored = path;
      if (copy) stored = (await call('dataset.take', { path })).path;
      else if (relative !== null) stored = relative;
      else await call('dataset.trust', { path });
      const source: SourceDoc = {
        id: crypto.randomUUID(),
        name: name.trim(),
        kind: 'file',
        path: stored,
        ...options,
      };
      const allRows = (name: string): ViewDoc => ({
        id: crypto.randomUUID(),
        name,
        description: '',
        query: `SELECT * FROM ${sqlName(source.name)}`,
      });
      if (dataset) {
        let part = source.id;
        const added = await change(dataset, (doc) => {
          const sources = [...doc.sources, source];
          if (!stay) return { sources };
          const all = t('Mọi dòng của {name}', { name: source.name });
          const view = allRows(freeViewName(all, namesIn(doc)));
          part = view.id;
          return { sources, views: [...doc.views, view] };
        });
        if (added) {
          if (!stay) openDataset(dataset, { kind: 'source', id: source.id });
          close({ dataset, part });
        }
        return;
      }
      const all = stay ? allRows(t('Tất cả dòng')) : null;
      const made = await createDataset(title.trim(), source, all ? [all] : [], !stay);
      if (made) close({ dataset: made, part: all?.id ?? source.id });
    } catch (error) {
      toastError(t('Chưa thêm được nguồn'), error);
    } finally {
      setBusy(false);
    }
  };
  const force = (column: string, kind: ColumnKind | null) =>
    setOptions(({ columns: { [column]: _, ...rest } = {}, ...others }) => ({
      ...others,
      columns: kind ? { ...rest, [column]: kind } : rest,
    }));

  return (
    <Dialog
      title={dataset ? t('Thêm nguồn từ file') : t('Dataset mới từ file')}
      size="lg"
      steady
      busy={busy}
      onClose={() => close()}
      onSubmit={() => void submit()}
      submitLabel={dataset ? t('Thêm nguồn') : t('Tạo dataset')}
      submitDisabled={
        !look || problem !== null || !name.trim() || clash || (!dataset && !title.trim())
      }
    >
      <p className={styles.file}>
        <span className="mono selectable">{dropped ? baseName(path) : path}</span>
        {look && <span>{formatBytes(look.size)}</span>}
      </p>
      <div className={styles.names}>
        {!dataset && <TextField label={t('Tên dataset')} value={title} onChange={setTitle} />}
        <TextField
          label={t('Tên bảng trong SQL')}
          mono
          value={name}
          onChange={setName}
          error={clash ? t('Dataset đã có nguồn hoặc view tên này') : null}
          data-first-focus
        />
      </div>
      {look && <ReadOptionFields look={look} options={options} onChange={setOptions} />}
      {problem && <Banner kind="error">{problem}</Banner>}
      {look ? (
        <>
          <PreviewTable look={look} forced={options.columns ?? {}} onForce={force} />
          <p className={styles.note}>
            {t('Xem trước {count} dòng đầu.', { count: formatNumber(look.rows.length) })}{' '}
            {look.ragged > 0 &&
              t('{count} dòng có số ô lệch với dòng đầu.', { count: formatNumber(look.ragged) })}
          </p>
        </>
      ) : (
        !problem && (
          <div className={styles.waiting}>
            <Spinner size={18} />
          </div>
        )
      )}
      {!inside && (
        <div className={styles.copy}>
          <Checkbox
            label={t('Chép file vào workspace')}
            checked={copy}
            disabled={dropped}
            onChange={setChosen}
          />
          <p className={styles.note}>
            {dropped
              ? t('File thả vào được chép vào datasets/files của workspace.')
              : !copy
                ? t('Workspace chỉ ghi đường dẫn, máy khác sẽ không có file này.')
                : t('Bản chép nằm ở datasets/files và đi cùng workspace.')}{' '}
            {look && look.size >= COPIED && t('File lớn: Git giữ mọi phiên bản nên kho sẽ phình.')}
          </p>
        </div>
      )}
    </Dialog>
  );
}
