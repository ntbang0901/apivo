import {
  ArrowDownToLine,
  ArrowUpFromLine,
  GitBranch,
  GitPullRequestArrow,
  Link,
  MoreHorizontal,
  RefreshCw,
  UserRound,
} from 'lucide-react';
import type { GitStatus } from '@/engine/api';
import { t } from '@/i18n';
import { useMemory } from '@/state/memory';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { fetchRemote, openRequestPage, pull, push, sync } from './actions';
import { AUTO_KEY, type Auto, EVERY, NO_AUTO } from './auto';
import { chooseBranch } from './BranchDialog';
import { addRemote, setIdentity } from './dialogs';
import styles from './git.module.css';
import { useGit } from './state';

export function RemoteBar({ status }: { status: GitStatus }) {
  const busy = useGit((state) => state.busy);
  const [auto, setAuto] = useMemory<Auto>(AUTO_KEY, NO_AUTO);
  const { branch, head, upstream, ahead, behind, remotes } = status;
  const idle = busy === null && !status.operation;
  const remote = remotes.length > 0;
  const menu = (): MenuEntry[] => [
    remote && {
      label: t('Fetch from the remote'),
      icon: RefreshCw,
      disabled: !idle,
      onSelect: () => void fetchRemote(),
    },
    remote && {
      label: t('Open the pull request page'),
      icon: GitPullRequestArrow,
      disabled: !idle || !branch,
      onSelect: () => void openRequestPage(),
    },
    {
      label: remote ? t('Change the remote URL…') : t('Add a remote…'),
      icon: Link,
      onSelect: () => void addRemote(),
    },
    { label: t('Name and email on commits…'), icon: UserRound, onSelect: () => void setIdentity() },
    '-',
    { heading: t('Automatic while the app is open') },
    {
      label: t('Auto fetch'),
      checked: auto.fetch,
      stay: true,
      onSelect: () => setAuto({ ...auto, fetch: !auto.fetch }),
    },
    {
      label: t('Auto sync: commit, pull, push'),
      checked: auto.sync,
      stay: true,
      onSelect: () => setAuto({ ...auto, sync: !auto.sync }),
    },
    {
      label: t('Interval'),
      items: EVERY.map((every) => ({
        label: t('{count} {count:minute|minutes}', { count: every }),
        checked: auto.every === every,
        onSelect: () => setAuto({ ...auto, every }),
      })),
    },
  ];
  return (
    <div className={styles.remote}>
      <div className={styles.line}>
        <Button
          variant="ghost"
          size="sm"
          icon={GitBranch}
          className={styles.branch}
          title={t('Switch or create a branch')}
          disabled={!head}
          onClick={chooseBranch}
        >
          <span className={styles.name}>{branch ?? t('at commit {id}', { id: head ?? '' })}</span>
        </Button>
        <Menu align="end" items={menu}>
          <IconButton label={t('More Git actions')} icon={MoreHorizontal} size="sm" />
        </Menu>
      </div>
      {remote ? (
        <div className={styles.line}>
          <Button
            size="sm"
            variant="primary"
            icon={RefreshCw}
            disabled={!idle || !branch}
            title={t('Commit the selected items, pull, then push')}
            onClick={() => void sync()}
          >
            {t('Sync')}
          </Button>
          <Button
            size="sm"
            icon={ArrowDownToLine}
            busy={busy === 'pull'}
            disabled={!idle || !upstream}
            onClick={() => void pull()}
          >
            {behind ? t('Pull {count}', { count: behind }) : 'Pull'}
          </Button>
          <Button
            size="sm"
            icon={ArrowUpFromLine}
            busy={busy === 'push'}
            disabled={!idle || !branch || !head}
            onClick={() => void push()}
          >
            {ahead ? t('Push {count}', { count: ahead }) : 'Push'}
          </Button>
        </div>
      ) : (
        <p className={styles.hint}>
          {t('There is no remote, so history stays on this machine.')}{' '}
          <button type="button" className={styles.link} onClick={() => void addRemote()}>
            {t('Add a remote…')}
          </button>
        </p>
      )}
    </div>
  );
}
