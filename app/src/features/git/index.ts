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
import { english } from './english';
import { GitStatusItem } from './GitStatus';
import { GitView } from './GitView';
import { pickedChanges, useGit, watchGit } from './state';

watchGit();
startAuto();

const status = () => useGit.getState().status;
const isReady = () => status()?.state === 'ready';
const hasRemote = () => isReady() && Boolean(status()?.remotes.length);

/** Mở khung Git rồi đưa con trỏ tới ô lời commit. */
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
  english,
  sidebar: [
    { id: 'git', title: () => 'Git', icon: GitBranch, order: 10, place: 'tab', component: GitView },
  ],
  status: [
    { id: 'git', title: () => t('Nhánh Git'), side: 'left', order: 15, component: GitStatusItem },
  ],
  tabs: [
    { type: 'gitDiff', component: DiffTab, label: DiffLabel },
    {
      type: 'gitConflicts',
      component: ConflictsTab,
      label: ConflictsLabel,
      name: () => t('Xung đột'),
    },
  ],
  commands: [
    command('view.git', () => t('Mở mục Git'), {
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
    command('git.sync', () => t('Git: đồng bộ (commit, pull, push)'), {
      icon: RefreshCw,
      enabled: hasRemote,
      menu: ['file', 421],
      run: () => sync(),
    }),
    command('git.pull', () => t('Git: lấy về (pull)'), {
      icon: ArrowDownToLine,
      enabled: () => hasRemote() && Boolean(status()?.upstream),
      menu: ['file', 422],
      run: () => pull(),
    }),
    command('git.push', () => t('Git: đẩy lên (push)'), {
      icon: ArrowUpFromLine,
      enabled: hasRemote,
      menu: ['file', 423],
      run: () => push(),
    }),
    command('git.fetch', () => t('Git: hỏi remote có gì mới (fetch)'), {
      enabled: hasRemote,
      run: () => fetchRemote(),
    }),
    command('git.branch', () => t('Git: chuyển hoặc tạo nhánh…'), {
      icon: GitBranch,
      enabled: () => Boolean(status()?.head),
      run: () => chooseBranch(),
    }),
    command('git.request', () => t('Git: mở trang tạo pull request'), {
      icon: GitPullRequestArrow,
      enabled: () => hasRemote() && Boolean(status()?.branch),
      run: () => openRequestPage(),
    }),
    command('git.conflicts', () => t('Git: giải quyết xung đột'), {
      icon: GitMerge,
      enabled: () => Boolean(status()?.operation),
      run: () => openConflicts(),
    }),
    command('git.init', () => t('Khởi tạo Git cho workspace'), {
      enabled: () => status()?.state === 'none' && !useSession.getState().workspace?.scratch,
      run: () => init(),
    }),
  ],
};
