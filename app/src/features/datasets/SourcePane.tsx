import { FileCode2, FileInput, RefreshCw, Settings2, Trash2 } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { DatasetDoc, SourceDoc, SourceShape } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { toastError } from '@/ui/toast';
import { attempt } from '../parts/items';
import { change, keptPath, pickDataFile, removePart, renamePart } from './actions';
import { EarlyRows } from './EarlyRows';
import { readShape } from './follow';
import { InlineName } from './InlineName';
import { editReading } from './ReadDialog';
import { ResultTable } from './ResultTable';
import { runQuery } from './run';
import styles from './SourcePane.module.css';
import { sqlName } from './sql';
import { fillSource, pick, runKey, useDatasets, writeDraft } from './state';
import { rowCount } from './words';

interface Props {
  id: string;
  doc: DatasetDoc;
  source: SourceDoc;
}

/** Thông tin và dữ liệu của một nguồn. */
export function SourcePane({ id, doc, source }: Props) {
  const part = { kind: 'source' as const, id: source.id };
  const key = runKey(id, part);
  const run = useDatasets(({ runs }) => runs[key]);
  const shape = useDatasets(({ shapes }) => shapes[id]?.[source.id]);
  const [reloading, setReloading] = useState(false);
  const read = JSON.stringify(source);
  const usable = shape === undefined || shape.status === 'ready' || shape.status === 'notLoaded';
  // biome-ignore lint/correctness/useExhaustiveDependencies: nạp lại khi cách đọc hay file đổi
  useEffect(() => {
    const known = useDatasets.getState().runs[key];
    if (usable && (!known || known.read !== read)) {
      void runQuery(id, key, { view: source.id }, [], read);
    }
  }, [key, read, usable]);

  const reload = async () => {
    setReloading(true);
    try {
      const job = crypto.randomUUID();
      fillSource(id, await call('dataset.load', { id, doc, source: source.id, fresh: true, job }));
      await runQuery(id, key, { view: source.id }, [], read);
    } catch (error) {
      toastError(t('Chưa nạp lại được'), errorMessage(error));
    } finally {
      setReloading(false);
    }
  };
  const trust = async () => {
    const done = await attempt(t('Chưa cho đọc được'), () =>
      call('dataset.trust', { path: source.path }),
    );
    if (done !== null) await readShape(id);
  };
  const replace = async () => {
    const path = await pickDataFile();
    if (!path) return;
    const root = useSession.getState().workspace?.path ?? '';
    const kept = await attempt(t('Chưa thay được file'), () => keptPath(root, path));
    if (kept === null) return;
    await change(id, ({ sources }) => ({
      sources: sources.map((one) => (one.id === source.id ? { ...one, path: kept } : one)),
    }));
    await readShape(id);
  };
  const query = () => {
    writeDraft(id, `SELECT * FROM ${sqlName(source.name)}\nLIMIT 100`);
    pick(id, { kind: 'draft' });
  };

  return (
    <div className={styles.pane}>
      <div className={styles.head}>
        <InlineName
          label={t('Tên bảng trong SQL')}
          value={source.name}
          onRename={(name) => void renamePart(id, 'source', source.id, name)}
        />
        <Button size="sm" icon={FileCode2} onClick={query}>
          {t('Viết SQL')}
        </Button>
        <Button size="sm" icon={RefreshCw} busy={reloading} onClick={() => void reload()}>
          {t('Nạp lại')}
        </Button>
        <Button size="sm" icon={FileInput} onClick={() => void replace()}>
          {t('Thay file…')}
        </Button>
        <Button size="sm" icon={Settings2} onClick={() => void editReading(id, source)}>
          {t('Cách đọc…')}
        </Button>
        <Button size="sm" icon={Trash2} onClick={() => void removePart(id, 'source', source.id)}>
          {t('Bỏ nguồn')}
        </Button>
      </div>
      <p className={styles.facts}>
        <span className="mono selectable">{source.path}</span>
        {shape && <Facts shape={shape} />}
      </p>
      {shape && shape.status === 'untrusted' && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => void trust()}>
              {t('Cho đọc file này')}
            </Button>
          }
        >
          {t('File này nằm ngoài workspace và máy này chưa cho đọc.')}
        </Banner>
      )}
      {shape && (shape.status === 'missing' || shape.status === 'broken') && (
        <Banner
          kind="error"
          actions={
            <>
              <Button size="sm" onClick={() => void replace()}>
                {t('Chọn file khác…')}
              </Button>
              <Button size="sm" onClick={() => void readShape(id)}>
                {t('Thử lại')}
              </Button>
            </>
          }
        >
          {shape.message}
        </Banner>
      )}
      {usable && run && (
        <ResultTable
          runKey={key}
          run={run}
          name={source.name}
          meanwhile={run.loading && <EarlyRows source={source} />}
        />
      )}
    </div>
  );
}

function Facts({ shape }: { shape: SourceShape }) {
  return (
    <>
      {shape.status !== 'missing' && <span>{formatBytes(shape.size)}</span>}
      {shape.rows !== null && <span>{rowCount(shape.rows)}</span>}
      {shape.columns.length > 0 && (
        <span>{t('{count} cột', { count: formatNumber(shape.columns.length) })}</span>
      )}
      {shape.ragged > 0 && (
        <span>
          {t('{count} dòng có số ô lệch với dòng đầu.', { count: formatNumber(shape.ragged) })}
        </span>
      )}
      {!shape.inside && <span>{t('Nằm ngoài workspace: máy khác sẽ không có file này.')}</span>}
    </>
  );
}
