import { ArrowDown, ArrowUp, GitBranch, TriangleAlert } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { StatusButton } from '@/shell/StatusButton';
import { useShortcut } from '@/shell/shortcuts';
import { chooseBranch } from './BranchDialog';
import styles from './git.module.css';
import { useGit } from './state';

/** Nhánh đang đứng ở thanh dưới, kèm số commit hơn kém remote. */
export function GitStatusItem() {
  const status = useGit((state) => state.status);
  const shortcut = useShortcut('view.git');
  if (status?.state !== 'ready') return null;
  const { branch, head, ahead, behind, changes, operation } = status;
  const name = branch ?? head ?? t('chưa có commit');
  return (
    <>
      <StatusButton
        icon={GitBranch}
        title={t('Chuyển hoặc tạo nhánh')}
        onClick={() => (head ? chooseBranch() : showArea('sidebar', 'git'))}
      >
        <span className={styles.statusName}>{name}</span>
      </StatusButton>
      <StatusButton
        icon={operation ? TriangleAlert : undefined}
        title={t('Mở mục Git')}
        shortcut={shortcut}
        onClick={() => showArea('sidebar', 'git')}
      >
        {operation ? (
          t('đang ghép dở')
        ) : (
          <>
            {behind > 0 && (
              <span className={styles.ahead}>
                <ArrowDown size={11} aria-hidden />
                <span className="sr-only">{t('cần lấy về')} </span>
                {behind}
              </span>
            )}
            {ahead > 0 && (
              <span className={styles.ahead}>
                <ArrowUp size={11} aria-hidden />
                <span className="sr-only">{t('chưa đẩy lên')} </span>
                {ahead}
              </span>
            )}
            <span>{t('{count} thay đổi', { count: changes.filter(({ own }) => own).length })}</span>
          </>
        )}
      </StatusButton>
    </>
  );
}
