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
      label: t('Hỏi remote có gì mới (fetch)'),
      icon: RefreshCw,
      disabled: !idle,
      onSelect: () => void fetchRemote(),
    },
    remote && {
      label: t('Mở trang tạo pull request'),
      icon: GitPullRequestArrow,
      disabled: !idle || !branch,
      onSelect: () => void openRequestPage(),
    },
    {
      label: remote ? t('Đổi địa chỉ remote…') : t('Thêm remote…'),
      icon: Link,
      onSelect: () => void addRemote(),
    },
    { label: t('Tên và email trên commit…'), icon: UserRound, onSelect: () => void setIdentity() },
    '-',
    { heading: t('Tự làm khi app đang mở') },
    {
      label: t('Tự fetch'),
      checked: auto.fetch,
      stay: true,
      onSelect: () => setAuto({ ...auto, fetch: !auto.fetch }),
    },
    {
      label: t('Tự đồng bộ: commit, pull, push'),
      checked: auto.sync,
      stay: true,
      onSelect: () => setAuto({ ...auto, sync: !auto.sync }),
    },
    {
      label: t('Cách nhau§tự làm'),
      items: EVERY.map((every) => ({
        label: t('{count} phút', { count: every }),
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
          title={t('Chuyển hoặc tạo nhánh')}
          disabled={!head}
          onClick={chooseBranch}
        >
          <span className={styles.name}>
            {branch ?? t('đứng ở commit {id}', { id: head ?? '' })}
          </span>
        </Button>
        <Menu align="end" items={menu}>
          <IconButton label={t('Việc khác với Git')} icon={MoreHorizontal} size="sm" />
        </Menu>
      </div>
      {remote ? (
        <div className={styles.line}>
          <Button
            size="sm"
            variant="primary"
            icon={RefreshCw}
            disabled={!idle || !branch}
            title={t('Commit những mục đang chọn, lấy về rồi đẩy lên')}
            onClick={() => void sync()}
          >
            {t('Đồng bộ')}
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
          {t('Chưa có remote nên mới lưu trên máy này.')}{' '}
          <button type="button" className={styles.link} onClick={() => void addRemote()}>
            {t('Thêm remote…')}
          </button>
        </p>
      )}
    </div>
  );
}
