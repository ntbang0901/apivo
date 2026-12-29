import { FileCode2, FileInput, RefreshCw, Settings2, Trash2 } from 'lucide-react';
import { useEffect } from 'react';
import type { DatasetDoc, SourceDoc, SourceShape } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, sentence, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { attempt } from '../parts/items';
import { keptPath, pickDataFile } from './actions';
import { EarlyRows } from './EarlyRows';
import { readShape } from './follow';
import { InlineName } from './InlineName';
import { change, removePart, renamePart } from './parts';
import { editReading } from './ReadDialog';
import { ResultTable } from './ResultTable';
import { reloadSource, runQuery } from './run';
import styles from './SourcePane.module.css';
import { sqlName } from './sql';
import { draftOf, pick, runKey, useDatasets, writeDraft } from './state';
import { rowCount } from './words';

interface Props {
  id: string;
  doc: DatasetDoc;
  source: SourceDoc;
}

/** The opening query when "Write SQL" is pressed, so there is something runnable to edit at once. */
const starterOf = ({ name }: SourceDoc) => `SELECT * FROM ${sqlName(name)}\nLIMIT 100`;

/** The information and data of one source. */
export function SourcePane({ id, doc, source }: Props) {
  const part = { kind: 'source' as const, id: source.id };
  const key = runKey(id, part);
  const run = useDatasets(({ runs }) => runs[key]);
  const shape = useDatasets(({ shapes }) => shapes[id]?.[source.id]);
  const read = JSON.stringify(source);
  const usable = shape === undefined || shape.status === 'ready' || shape.status === 'notLoaded';
  // biome-ignore lint/correctness/useExhaustiveDependencies: reload when the reading settings or file change
  useEffect(() => {
    const known = useDatasets.getState().runs[key];
    if (usable && (!known || known.read !== read)) {
      void runQuery(id, key, { view: source.id }, [], read);
    }
  }, [key, read, usable]);

  const trust = async () => {
    const done = await attempt(t("Couldn't allow the file"), () =>
      call('dataset.trust', { path: source.path }),
    );
    if (done !== null) await readShape(id);
  };
  const replace = async () => {
    const path = await pickDataFile();
    if (!path) return;
    const root = useSession.getState().workspace?.path ?? '';
    const kept = await attempt(t("Couldn't replace the file"), () => keptPath(root, path));
    if (kept === null) return;
    await change(id, ({ sources }) => ({
      sources: sources.map((one) => (one.id === source.id ? { ...one, path: kept } : one)),
    }));
    await readShape(id);
  };
  const query = async () => {
    const typed = draftOf(id).trim();
    const isTyped = typed && !doc.sources.some((one) => starterOf(one) === typed);
    if (isTyped) {
      const sure = await confirm({
        title: t('Replace the unsaved query?'),
        message: t('The query you were writing will be lost. To keep it, save it as a view first.'),
        confirmLabel: t('Replace'),
        danger: true,
      });
      if (!sure) return;
    }
    writeDraft(id, starterOf(source));
    pick(id, { kind: 'draft' });
  };

  return (
    <div className={styles.pane}>
      <div className={styles.head}>
        <InlineName
          label={t('Table name in SQL')}
          value={source.name}
          onRename={(name) => void renamePart(id, 'source', source.id, name)}
        />
        <Button size="sm" icon={FileCode2} onClick={() => void query()}>
          {t('Write SQL')}
        </Button>
        <Button
          size="sm"
          icon={RefreshCw}
          disabled={!usable || run?.running}
          onClick={() => void reloadSource(id, source, read)}
        >
          {t('Reload')}
        </Button>
        <Button size="sm" icon={FileInput} onClick={() => void replace()}>
          {t('Replace file…')}
        </Button>
        <Button
          size="sm"
          icon={Settings2}
          disabled={shape?.status === 'untrusted'}
          onClick={() => void editReading(id, source)}
        >
          {t('Read options…')}
        </Button>
        <Button size="sm" icon={Trash2} onClick={() => void removePart(id, 'source', source.id)}>
          {t('Remove source')}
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
              {t('Allow this file')}
            </Button>
          }
        >
          {t("This file is outside the workspace and isn't allowed on this machine yet.")}
        </Banner>
      )}
      {shape && (shape.status === 'missing' || shape.status === 'broken') && (
        <Banner
          kind="error"
          actions={
            <>
              <Button size="sm" onClick={() => void replace()}>
                {t('Choose another file…')}
              </Button>
              <Button size="sm" onClick={() => void readShape(id)}>
                {t('Try again')}
              </Button>
            </>
          }
        >
          {sentence(shape.message ?? '')}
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
        <span>
          {t('{count} {count:column|columns}', { count: formatNumber(shape.columns.length) })}
        </span>
      )}
      {shape.ragged > 0 && (
        <span>
          {t('{count} {count:row has|rows have} a different number of cells than the first row.', {
            count: formatNumber(shape.ragged),
          })}
        </span>
      )}
      {!shape.inside && (
        <span>{t("Outside the workspace: other machines won't have this file.")}</span>
      )}
    </>
  );
}
