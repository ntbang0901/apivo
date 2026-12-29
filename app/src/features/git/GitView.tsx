import { AlertTriangle, GitBranch, RefreshCw } from 'lucide-react';
import { useEffect } from 'react';
import type { GitStatus } from '@/engine/api';
import { call } from '@/engine/client';
import { typeInTerminal } from '@/features/parts/typeInTerminal';
import { t } from '@/i18n';
import { ScratchOnly } from '@/shell/Scratch';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { useSession } from '@/state/session';
import { Button, IconButton } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { Banner, EmptyState } from '@/ui/Notice';
import { BusyLine } from '@/ui/Spinner';
import { during, init, openConflicts, pull } from './actions';
import { ChangeList } from './ChangeList';
import { CommitBox } from './CommitBox';
import { addRemote, setIdentity } from './dialogs';
import styles from './git.module.css';
import { useKeptFocus } from './keepFocus';
import { RemoteBar } from './RemoteBar';
import { StepLine } from './StepLine';
import { type Problem, refresh, useGit } from './state';

const OPERATIONS = {
  merge: () => t('Merge in progress'),
  rebase: () => t('Rebase in progress'),
  cherryPick: () => t('Cherry-pick in progress'),
  revert: () => t('Revert in progress'),
};

/** The next step offered right away when git reports an error. */
function nextStep({ trouble, step }: Problem) {
  if (trouble === 'Auth' || trouble === 'HostKey') {
    // A public repository pulls without asking, so only running the very action that failed makes it ask.
    const command = step === 'push' ? 'git push' : 'git fetch';
    return { label: t('Sign in from the terminal'), run: () => typeInTerminal(command) };
  }
  if (trouble === 'NoRepo')
    return { label: t('Change the remote URL…'), run: () => void addRemote() };
  if (trouble === 'Behind') return { label: t('Pull'), run: () => void pull() };
  if (trouble === 'Identity')
    return { label: t('Set name and email'), run: () => void setIdentity() };
  if (trouble === 'Conflict') return { label: t('Show conflicts'), run: openConflicts };
  return null;
}

async function abort(): Promise<void> {
  const isAgreed = await confirm({
    title: t('Abort the merge in progress?'),
    message: t(
      'Everything goes back to how it was before the merge, including the choices you made.',
    ),
    confirmLabel: t('Abort merge'),
    danger: true,
  });
  if (!isAgreed) return;
  await during('merge', t('Could not abort the merge'), () => call('git.abort'));
}

function Ready({ status }: { status: GitStatus }) {
  const conflicts =
    status.changes.filter(({ action }) => action === 'conflict').length + status.conflictsOutside;
  const { outside, stagedOutside, operation, changes } = status;
  return (
    <div className={styles.ready}>
      <RemoteBar status={status} />
      {operation && (
        <Banner
          kind="warn"
          actions={
            <>
              <Button size="sm" variant="primary" onClick={openConflicts}>
                {conflicts ? t('Resolve') : t('Finish')}
              </Button>
              <Button size="sm" onClick={() => void abort()}>
                {t('Abort merge')}
              </Button>
            </>
          }
        >
          {[
            OPERATIONS[operation](),
            conflicts ? t('{count} {count:conflict|conflicts} left', { count: conflicts }) : '',
          ]
            .filter(Boolean)
            .join('. ')}
        </Banner>
      )}
      {changes.length ? (
        <>
          <CommitBox />
          <ChangeList changes={changes} />
        </>
      ) : (
        <EmptyState title={t('No changes')}>
          {status.head
            ? t('The workspace matches the latest commit.')
            : t('There is no commit yet, and the workspace has nothing to commit.')}
        </EmptyState>
      )}
      {(outside > 0 || stagedOutside > 0) && (
        <p className={styles.outside}>
          {t(
            'The repository has {count} changed {count:file|files} outside the workspace. The app leaves {count:it|them} alone.',
            {
              count: outside,
            },
          )}{' '}
          {stagedOutside > 0 &&
            t(
              '{count} of them {count:is|are} already staged; commits made here do not include {count:it|them}.',
              {
                count: stagedOutside,
              },
            )}
        </p>
      )}
    </div>
  );
}

/** The Git section in the sidebar. */
export function GitView() {
  const isScratch = useSession((state) => state.workspace?.scratch);
  if (!isScratch) return <Repository />;
  return (
    <SidebarFrame title="Git">
      <ScratchOnly />
    </SidebarFrame>
  );
}

function Repository() {
  const { status, problem, busy } = useGit();
  useEffect(() => void refresh(), []);
  const next = problem && nextStep(problem);
  const kept = useKeptFocus();
  return (
    <SidebarFrame
      title="Git"
      actions={
        <IconButton
          label={t('Refresh status')}
          icon={RefreshCw}
          size="sm"
          onClick={() => void refresh()}
        />
      }
    >
      <div className={styles.view} {...kept}>
        <StepLine className={styles.busy} />
        {problem && (
          <Banner
            kind={problem.trouble === 'Stopped' ? 'info' : 'error'}
            actions={
              <>
                {next && (
                  <Button size="sm" variant="primary" onClick={next.run}>
                    {next.label}
                  </Button>
                )}
                <Button size="sm" onClick={() => useGit.setState({ problem: null })}>
                  {t('Hide')}
                </Button>
              </>
            }
          >
            <strong>{problem.title}.</strong> {problem.message}
          </Banner>
        )}
        {status === null ? (
          !problem && <BusyLine className={styles.hint}>{t('Reading Git…')}</BusyLine>
        ) : status.state === 'missing' ? (
          <EmptyState icon={AlertTriangle} title={t('Git is not installed')}>
            {t(
              'Install git and reopen the app: on macOS run xcode-select --install in Terminal, on Windows download it from git-scm.com. Everything else in the app works as usual.',
            )}
          </EmptyState>
        ) : status.state === 'none' ? (
          <EmptyState
            icon={GitBranch}
            title={t('This workspace does not use Git yet')}
            actions={
              <Button variant="primary" busy={busy === 'init'} onClick={() => void init()}>
                {t('Initialize Git')}
              </Button>
            }
          >
            {t(
              'Git keeps every version and syncs the workspace between machines or with colleagues through a shared repository.',
            )}
          </EmptyState>
        ) : (
          <Ready status={status} />
        )}
      </div>
    </SidebarFrame>
  );
}
