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
import { Skeleton } from '@/ui/Skeleton';
import { TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { toastError } from '@/ui/toast';
import styles from './AddSourceDialog.module.css';
import {
  COPIED,
  createDataset,
  freeSourceName,
  freeViewName,
  namesIn,
  openDataset,
} from './actions';
import { PreviewTable } from './PreviewTable';
import { change } from './parts';
import { inWorkspace } from './paths';
import { ReadOptionFields } from './ReadOptionFields';
import { sqlName } from './sql';

interface Props {
  /** A file on the machine, or the temporary copy of a file just dropped in. */
  path: string;
  /** `null` creates a new dataset. */
  dataset: string | null;
  /** Dropped files have no path to point to, so they can only be copied. */
  dropped: boolean;
  /**
   * Stays where you are instead of opening the dataset, and adds a view taking every row of the new source.
   */
  stay?: boolean;
  close: (added?: Added) => void;
}

export interface Added {
  dataset: string;
  /** The source or view just added, usable as data at once. */
  part: string;
}

export const addSource = (props: Omit<Props, 'close'>) =>
  openDialog<Added | undefined>((close) => <AddSourceDialog {...props} close={close} />);

const baseName = (path: string) => path.split(/[/\\]/).pop() ?? path;

/** Names already in the receiving dataset, so the new name does not clash. */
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
        const wanted = t('All rows of {name}', { name: source.name });
        const view = stay ? allRows(freeViewName(wanted, [...taken, source.name])) : null;
        const added = await change(dataset, ({ sources, views }) => ({
          sources: [...sources, source],
          views: view ? [...views, view] : views,
        }));
        if (added) {
          if (!stay) openDataset(dataset, { kind: 'source', id: source.id });
          close({ dataset, part: view?.id ?? source.id });
        }
        return;
      }
      const all = stay ? allRows(t('All rows')) : null;
      const made = await createDataset(title.trim(), source, all ? [all] : [], !stay);
      if (made) close({ dataset: made, part: all?.id ?? source.id });
    } catch (error) {
      toastError(t("Couldn't add the source"), error);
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
      title={dataset ? t('Add a source from a file') : t('New dataset from a file')}
      size="lg"
      steady
      busy={busy}
      onClose={() => close()}
      onSubmit={() => void submit()}
      submitLabel={dataset ? t('Add source') : t('Create dataset')}
      submitDisabled={
        !look || problem !== null || !name.trim() || clash || (!dataset && !title.trim())
      }
    >
      <p className={styles.file}>
        <span className="mono selectable">{dropped ? baseName(path) : path}</span>
        {look && <span>{formatBytes(look.size)}</span>}
      </p>
      <div className={styles.names}>
        {!dataset && <TextField label={t('Dataset name')} value={title} onChange={setTitle} />}
        <TextField
          label={t('Table name in SQL')}
          mono
          value={name}
          onChange={setName}
          error={clash ? t('This dataset already has a source or view with that name') : null}
          data-first-focus
        />
      </div>
      {look && <ReadOptionFields look={look} options={options} onChange={setOptions} />}
      {problem && <Banner kind="error">{problem}</Banner>}
      {look ? (
        <>
          <PreviewTable look={look} forced={options.columns ?? {}} onForce={force} />
          <p className={styles.note}>
            {t('Previewing the first {count} {count:row|rows}.', {
              count: formatNumber(look.rows.length),
            })}{' '}
            {look.ragged > 0 &&
              t(
                '{count} {count:row has|rows have} a different number of cells than the first row.',
                { count: formatNumber(look.ragged) },
              )}
          </p>
        </>
      ) : (
        !problem && <Skeleton />
      )}
      {!inside && (
        <div className={styles.copy}>
          <Checkbox
            label={t('Copy the file into the workspace')}
            checked={copy}
            disabled={dropped}
            onChange={setChosen}
          />
          <p className={styles.note}>
            {dropped
              ? t('Dropped files are copied into datasets/files in the workspace.')
              : !copy
                ? t("The workspace only records the path, so other machines won't have this file.")
                : t('The copy lives in datasets/files and travels with the workspace.')}{' '}
            {look &&
              look.size >= COPIED &&
              t('Large file: Git keeps every version, so the repository will grow.')}
          </p>
        </div>
      )}
    </Dialog>
  );
}
