import { type ReactNode, useEffect, useState } from 'react';
import type { KnownWorkspace, RemovalPlan } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { writeNow } from '@/state/later';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import { Checkbox } from '@/ui/Toggle';
import styles from './RemoveWorkspace.module.css';

interface Props {
  known: Pick<KnownWorkspace, 'id' | 'name' | 'path'>;
  close: () => void;
}

/** Says exactly what will be lost before deleting. */
export function RemoveWorkspace({ known: { id, name, path }, close }: Props) {
  const [plan, setPlan] = useState<RemovalPlan | null>(null);
  const [takeOthers, setTakeOthers] = useState(false);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  useEffect(() => {
    // Text just typed has to be counted among the drafts to be lost.
    writeNow()
      .then(() => call('workspace.removal', { id }))
      .then(setPlan)
      .catch((error) => setProblem(errorMessage(error)));
  }, [id]);

  const whole = plan !== null && !plan.onlyEntries && (plan.others.length === 0 || takeOthers);
  const submit = async () => {
    setBusy(true);
    try {
      await call('workspace.remove', { id, whole });
      close();
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t('Delete the workspace {name}?', { name })}
      size="md"
      danger
      submitLabel={t('Move to Trash')}
      submitDisabled={!plan?.canTrash}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
      extra={<Button onClick={() => void platform.reveal(path)}>{t('Show in folder')}</Button>}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {!plan && !problem && <Spinner />}
      {plan && !plan.canTrash && (
        <Banner kind="warn">
          {t(
            "The app can't use this machine's Trash yet. Delete the folder yourself, then remove the workspace from the list.",
          )}
        </Banner>
      )}
      {plan && (
        <div className={styles.plan}>
          <Folder plan={plan} whole={whole} />
          {plan.others.length > 0 && !plan.onlyEntries && (
            <Checkbox
              label={t('Also delete the other items in the folder ({count}): {names}', {
                count: plan.others.length,
                names: listed(plan.others),
              })}
              checked={takeOthers}
              onChange={setTakeOthers}
            />
          )}
          <Local plan={plan} />
        </div>
      )}
    </Dialog>
  );
}

const SHOWN = 6;

function listed(names: string[]): string {
  const shown = names.slice(0, SHOWN).join(', ');
  const more = names.length - SHOWN;
  return more > 0 ? t('{names} and {more} more', { names: shown, more }) : shown;
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className={styles.part}>
      <h3>{title}</h3>
      {children}
    </section>
  );
}

function Folder({ plan, whole }: { plan: RemovalPlan; whole: boolean }) {
  return (
    <Part title={t('Goes to the system Trash, where you can get it back')}>
      <p className={`mono selectable ${styles.path}`}>
        {whole ? plan.path : `${plan.path}/{${plan.entries.join(', ')}}`}
      </p>
      <ul>
        {whole && plan.hasHistory && <li>{t('Includes the Git history in this folder.')}</li>}
        {whole && plan.companions.length > 0 && (
          <li>{t('Includes {names}.', { names: plan.companions.join(', ') })}</li>
        )}
        {plan.changes ? <li>{t('Uncommitted files: {count}.', { count: plan.changes })}</li> : null}
        {!whole && plan.others.length > 0 && (
          <li>{t('Left alone: {names}', { names: listed(plan.others) })}</li>
        )}
        {plan.onlyEntries && (
          <li>
            {t('Only what this app created is deleted, because {reason}.', {
              reason: plan.onlyEntries,
            })}
          </li>
        )}
      </ul>
    </Part>
  );
}

function Local({ plan: { data } }: { plan: RemovalPlan }) {
  const lost = [
    data.secrets && t('Secret values: {count}', { count: data.secrets }),
    data.drafts && t('Unsaved drafts: {count}', { count: data.drafts }),
    data.history && t('History entries: {count}', { count: data.history }),
    data.trash && t("Items in the app's own trash: {count}", { count: data.trash }),
  ].filter((line) => typeof line === 'string');
  return (
    <Part title={t('Gone from this machine permanently')}>
      {lost.length > 0 ? (
        <ul>
          {lost.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      ) : (
        <p>{t('No secret values, drafts or history.')}</p>
      )}
    </Part>
  );
}
