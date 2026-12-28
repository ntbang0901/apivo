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
import { during, init, openConflicts, pull, stop } from './actions';
import { ChangeList } from './ChangeList';
import { CommitBox } from './CommitBox';
import { addRemote, setIdentity } from './dialogs';
import styles from './git.module.css';
import { useKeptFocus } from './keepFocus';
import { RemoteBar } from './RemoteBar';
import { type Problem, refresh, type Step, useGit } from './state';

const STEPS: Record<Step, () => string> = {
  init: () => t('Đang khởi tạo…'),
  commit: () => t('Đang commit…'),
  pull: () => t('Đang lấy về…'),
  push: () => t('Đang đẩy lên…'),
  fetch: () => t('Đang hỏi remote…'),
  switch: () => t('Đang chuyển nhánh…'),
  discard: () => t('Đang bỏ thay đổi…'),
  merge: () => t('Đang ghép…'),
  branch: () => t('Đang xóa hay tạo lại nhánh…'),
};

const OPERATIONS = {
  merge: () => t('Đang ghép dở (merge)'),
  rebase: () => t('Đang rebase dở'),
  cherryPick: () => t('Đang cherry-pick dở'),
  revert: () => t('Đang revert dở'),
};

/** Việc làm tiếp được ngay khi git báo lỗi. */
function nextStep({ trouble, step }: Problem) {
  if (trouble === 'Auth' || trouble === 'HostKey') {
    // Repo công khai thì lấy về không hỏi gì, nên phải chạy đúng việc vừa hỏng mới được hỏi.
    const command = step === 'push' ? 'git push' : 'git fetch';
    return { label: t('Đăng nhập trong terminal'), run: () => typeInTerminal(command) };
  }
  if (trouble === 'NoRepo') return { label: t('Đổi địa chỉ remote…'), run: () => void addRemote() };
  if (trouble === 'Behind') return { label: t('Lấy về (pull)'), run: () => void pull() };
  if (trouble === 'Identity')
    return { label: t('Đặt tên và email'), run: () => void setIdentity() };
  if (trouble === 'Conflict') return { label: t('Xem xung đột'), run: openConflicts };
  return null;
}

async function abort(): Promise<void> {
  const isAgreed = await confirm({
    title: t('Hủy việc ghép đang dở?'),
    message: t('Mọi thứ trở về như trước khi ghép, kể cả những lựa chọn bạn đã làm.'),
    confirmLabel: t('Hủy ghép'),
    danger: true,
  });
  if (!isAgreed) return;
  await during('merge', t('Chưa hủy ghép được'), () => call('git.abort'));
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
                {conflicts ? t('Giải quyết') : t('Hoàn tất')}
              </Button>
              <Button size="sm" onClick={() => void abort()}>
                {t('Hủy ghép')}
              </Button>
            </>
          }
        >
          {[
            OPERATIONS[operation](),
            conflicts ? t('Còn {count} chỗ xung đột', { count: conflicts }) : '',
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
        <EmptyState title={t('Không có gì thay đổi')}>
          {status.head
            ? t('Workspace giống hệt commit gần nhất.')
            : t('Chưa có commit nào, và workspace chưa có gì để commit.')}
        </EmptyState>
      )}
      {(outside > 0 || stagedOutside > 0) && (
        <p className={styles.outside}>
          {t('Repo còn {count} file đã đổi ở ngoài workspace. App không đụng tới chúng.', {
            count: outside,
          })}{' '}
          {stagedOutside > 0 &&
            t('{count} file trong đó đã stage sẵn, commit ở đây không gồm chúng.', {
              count: stagedOutside,
            })}
        </p>
      )}
    </div>
  );
}

/** Mục Git trong thanh bên. */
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
  const { status, problem, busy, job } = useGit();
  useEffect(() => void refresh(), []);
  const next = problem && nextStep(problem);
  const kept = useKeptFocus();
  return (
    <SidebarFrame
      title="Git"
      actions={
        <IconButton
          label={t('Đọc lại trạng thái')}
          icon={RefreshCw}
          size="sm"
          onClick={() => void refresh()}
        />
      }
    >
      <div className={styles.view} {...kept}>
        {busy && (
          <BusyLine
            size={13}
            className={styles.busy}
            actions={
              job &&
              (busy === 'pull' || busy === 'push' || busy === 'fetch') && (
                <Button size="sm" variant="ghost" onClick={stop}>
                  {t('Dừng')}
                </Button>
              )
            }
          >
            {STEPS[busy]()}
          </BusyLine>
        )}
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
                  {t('Ẩn')}
                </Button>
              </>
            }
          >
            <strong>{problem.title}.</strong> {problem.message}
          </Banner>
        )}
        {status === null ? (
          !problem && <BusyLine className={styles.hint}>{t('Đang đọc Git…')}</BusyLine>
        ) : status.state === 'missing' ? (
          <EmptyState icon={AlertTriangle} title={t('Máy này chưa có git')}>
            {t(
              'Cài git rồi mở lại app: trên macOS chạy xcode-select --install trong Terminal, trên Windows tải từ git-scm.com. Mọi việc khác trong app vẫn dùng bình thường.',
            )}
          </EmptyState>
        ) : status.state === 'none' ? (
          <EmptyState
            icon={GitBranch}
            title={t('Workspace chưa dùng Git')}
            actions={
              <Button variant="primary" busy={busy === 'init'} onClick={() => void init()}>
                {t('Khởi tạo Git')}
              </Button>
            }
          >
            {t(
              'Git giữ lại mọi phiên bản, và đồng bộ workspace giữa các máy hay với đồng nghiệp qua một repo chung.',
            )}
          </EmptyState>
        ) : (
          <Ready status={status} />
        )}
      </div>
    </SidebarFrame>
  );
}
