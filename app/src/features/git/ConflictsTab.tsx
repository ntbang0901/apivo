import { FileCode, GitMerge } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { ConflictSide, GitConflict } from '@/engine/api';
import { call } from '@/engine/client';
import { openFile } from '@/features/parts/openFile';
import { typeInTerminal } from '@/features/parts/typeInTerminal';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { partName } from '@/shell/partNames';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { toast } from '@/ui/toast';
import { during } from './actions';
import styles from './git.module.css';
import { refresh, useGit } from './state';

const resolving = (work: () => Promise<unknown>) => during('merge', t('Could not merge'), work);

/** Once done, creates the merge commit, or continues the rest of the rebase. */
async function finish(): Promise<void> {
  const done = await during('merge', t('Could not finish'), () => call('git.finish'));
  if (!done) return;
  toast(done.value.left ? t('The next commit has conflicts too') : t('Merge finished'), {
    kind: done.value.left ? 'warn' : 'ok',
  });
}

/** One item both sides changed differently. One choice per field. */
function Conflict({ conflict }: { conflict: GitConflict }) {
  const [choices, setChoices] = useState<Record<string, ConflictSide>>({});
  const busy = useGit((state) => state.busy !== null);
  const { key, name, path, fields, deleted, whole, hidden } = conflict;
  const byField = !whole && !deleted && fields.length > 0;
  const chosen = fields.every((field) => choices[field.part]);
  const take = (side: ConflictSide) =>
    void resolving(() => call('git.resolve', { key, choices: {}, side }));
  return (
    <section className={styles.conflict} aria-label={name}>
      <h3 className={styles.title}>{name}</h3>
      <p className={styles.path}>{path}</p>
      {deleted && (
        <p>
          {deleted === 'theirs'
            ? t('They deleted this item, but you changed it.')
            : t('You deleted this item, but they changed it.')}
        </p>
      )}
      {whole && !deleted && (
        <p>{t('It cannot be split by field: take a whole version, or edit it by hand.')}</p>
      )}
      {hidden && <p className={styles.hint}>{t('Secret values are hidden.')}</p>}
      {byField &&
        fields.map((field) => (
          <fieldset key={field.part} className={styles.field}>
            <legend>{partName(field.part)}</legend>
            {(['mine', 'theirs'] as const).map((side) => (
              <label key={side} className={styles.side} data-chosen={choices[field.part] === side}>
                <span className={styles.check}>
                  <input
                    type="radio"
                    name={`${key} ${field.part}`}
                    checked={choices[field.part] === side}
                    onChange={() => setChoices({ ...choices, [field.part]: side })}
                  />
                  {side === 'mine' ? t('Mine') : t('Theirs')}
                </span>
                <pre className={styles.value}>{field[side] || t('(empty)')}</pre>
              </label>
            ))}
          </fieldset>
        ))}
      <div className={styles.buttons}>
        {byField && (
          <Button
            variant="primary"
            disabled={!chosen || busy}
            onClick={() => void resolving(() => call('git.resolve', { key, choices }))}
          >
            {t('Merge with these choices')}
          </Button>
        )}
        <Button disabled={busy} onClick={() => take('mine')}>
          {deleted === 'mine' ? t('Keep it deleted') : t('Use my whole version')}
        </Button>
        <Button disabled={busy} onClick={() => take('theirs')}>
          {deleted === 'theirs' ? t('Delete it, as they did') : t('Use their whole version')}
        </Button>
        {!deleted && (
          <>
            <Button variant="ghost" icon={FileCode} onClick={() => openFile(path)}>
              {t('Edit by hand')}
            </Button>
            <Button
              variant="ghost"
              disabled={busy}
              onClick={() => void resolving(() => call('git.markResolved', { key }))}
            >
              {t('Mark as resolved')}
            </Button>
          </>
        )}
      </div>
    </section>
  );
}

export function ConflictsTab() {
  const operation = useGit((state) => state.status?.operation ?? null);
  const reads = useGit((state) => state.reads);
  const outside = useGit((state) => state.status?.conflictsOutside ?? 0);
  const problem = useGit(({ problem }) => (problem?.step === 'merge' ? problem : null));
  const busy = useGit((state) => state.busy !== null);
  useEffect(() => void refresh(), []);
  const conflicts = useRefreshed(reads ? `conflicts ${reads}` : null, () => call('git.conflicts'));
  const list = conflicts.value;
  return (
    <div className={styles.page}>
      {problem && (
        <Banner kind="error">
          {problem.title}. {problem.message}
        </Banner>
      )}
      {conflicts.problem && <Banner kind="error">{conflicts.problem}</Banner>}
      {list?.map((conflict) => (
        <Conflict key={conflict.key} conflict={conflict} />
      ))}
      {list && !list.length && operation && outside > 0 && (
        <EmptyState
          icon={GitMerge}
          title={t('{count} conflicted {count:file|files} outside the workspace', {
            count: outside,
          })}
          actions={
            <>
              <Button variant="primary" onClick={() => typeInTerminal('git status')}>
                {t('Show in the terminal')}
              </Button>
              <Button onClick={() => void refresh()}>{t('Reload')}</Button>
            </>
          }
        >
          {t(
            'The app does not change files outside the workspace. Fix them with another tool and run git add, then come back here to finish.',
          )}
        </EmptyState>
      )}
      {list && !list.length && !(operation && outside > 0) && (
        <EmptyState
          icon={GitMerge}
          title={operation ? t('All conflicts are resolved') : t('Nothing is being merged')}
          actions={
            operation ? (
              <Button variant="primary" busy={busy} onClick={() => void finish()}>
                {t('Finish merge')}
              </Button>
            ) : undefined
          }
        >
          {operation ? t('Press finish to create the merge commit.') : undefined}
        </EmptyState>
      )}
    </div>
  );
}

export function ConflictsLabel() {
  return (
    <>
      <GitMerge size={14} aria-hidden />
      <span>{t('Conflict')}</span>
    </>
  );
}
