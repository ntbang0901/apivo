import {
  ArrowDownToLine,
  ArrowUpFromLine,
  GitBranch,
  GitCommitHorizontal,
  GitMerge,
  GitPullRequestArrow,
  RefreshCw,
} from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Command, Feature } from '@/shell/registry';
import { useSession } from '@/state/session';
import {
  commit,
  fetchRemote,
  init,
  openConflicts,
  openRequestPage,
  pull,
  push,
  sync,
} from './actions';
import { startAuto } from './auto';
import { chooseBranch } from './BranchDialog';
import { MESSAGE } from './CommitBox';
import { ConflictsLabel, ConflictsTab } from './ConflictsTab';
import { DiffLabel, DiffTab } from './DiffTab';
import { GitStatusItem } from './GitStatus';
import { GitView } from './GitView';
import { pickedChanges, useGit, watchGit } from './state';
import { vietnamese } from './vietnamese';

watchGit();
startAuto();

const status = () => useGit.getState().status;
const isReady = () => status()?.state === 'ready';
const hasRemote = () => isReady() && Boolean(status()?.remotes.length);

/** Opens the Git panel and focuses the commit message. */
function writeMessage(): void {
  showArea('sidebar', 'git');
  requestAnimationFrame(() => document.getElementById(MESSAGE)?.focus());
}

const command = (
  id: string,
  title: () => string,
  rest: Omit<Command, 'id' | 'title'>,
): Command => ({ id, title, ...rest });

export const git: Feature = {
  id: 'git',
  vietnamese,
  sidebar: [
    { id: 'git', title: () => 'Git', icon: GitBranch, order: 10, place: 'tab', component: GitView },
  ],
  status: [
    { id: 'git', title: () => t('Git branch'), side: 'left', order: 15, component: GitStatusItem },
  ],
  tabs: [
    { type: 'gitDiff', component: DiffTab, label: DiffLabel },
    {
      type: 'gitConflicts',
      component: ConflictsTab,
      label: ConflictsLabel,
      name: () => t('Conflict'),
    },
  ],
  commands: [
    command('view.git', () => t('Open Git'), {
      icon: GitBranch,
      shortcut: 'Mod+Shift+G',
      menu: ['view', 305],
      run: () => showArea('sidebar', 'git'),
    }),
    command('git.commit', () => t('Git: commit…'), {
      icon: GitCommitHorizontal,
      enabled: isReady,
      menu: ['file', 420],
      run: () => (pickedChanges().length && useGit.getState().message ? commit() : writeMessage()),
    }),
    command('git.sync', () => t('Git: sync (commit, pull, push)'), {
      icon: RefreshCw,
      enabled: hasRemote,
      menu: ['file', 421],
      run: () => sync(),
    }),
    command('git.pull', () => t('Git: pull'), {
      icon: ArrowDownToLine,
      enabled: () => hasRemote() && Boolean(status()?.upstream),
      menu: ['file', 422],
      run: () => pull(),
    }),
    command('git.push', () => t('Git: push'), {
      icon: ArrowUpFromLine,
      enabled: hasRemote,
      menu: ['file', 423],
      run: () => push(),
    }),
    command('git.fetch', () => t('Git: fetch from the remote'), {
      enabled: hasRemote,
      run: () => fetchRemote(),
    }),
    command('git.branch', () => t('Git: switch or create a branch…'), {
      icon: GitBranch,
      enabled: () => Boolean(status()?.head),
      run: () => chooseBranch(),
    }),
    command('git.request', () => t('Git: open the pull request page'), {
      icon: GitPullRequestArrow,
      enabled: () => hasRemote() && Boolean(status()?.branch),
      run: () => openRequestPage(),
    }),
    command('git.conflicts', () => t('Git: resolve conflicts'), {
      icon: GitMerge,
      enabled: () => Boolean(status()?.operation),
      run: () => openConflicts(),
    }),
    command('git.init', () => t('Initialize Git for this workspace'), {
      enabled: () => status()?.state === 'none' && !useSession.getState().workspace?.scratch,
      run: () => init(),
    }),
  ],
};
