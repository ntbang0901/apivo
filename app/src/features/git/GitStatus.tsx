import { ArrowDown, ArrowUp, GitBranch, TriangleAlert } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { StatusButton } from '@/shell/StatusButton';
import { useShortcut } from '@/shell/shortcuts';
import { chooseBranch } from './BranchDialog';
import styles from './git.module.css';
import { useGit } from './state';

/** The current branch in the status bar, with commits ahead and behind the remote. */
export function GitStatusItem() {
  const status = useGit((state) => state.status);
  const shortcut = useShortcut('view.git');
  if (status?.state !== 'ready') return null;
  const { branch, head, ahead, behind, changes, operation } = status;
  const name = branch ?? head ?? t('no commit yet');
  return (
    <>
      <StatusButton
        icon={GitBranch}
        title={t('Switch or create a branch')}
        onClick={() => (head ? chooseBranch() : showArea('sidebar', 'git'))}
      >
        <span className={styles.statusName}>{name}</span>
      </StatusButton>
      <StatusButton
        icon={operation ? TriangleAlert : undefined}
        title={t('Open Git')}
        shortcut={shortcut}
        onClick={() => showArea('sidebar', 'git')}
      >
        {operation ? (
          t('merging')
        ) : (
          <>
            {behind > 0 && (
              <span className={styles.ahead}>
                <ArrowDown size={11} aria-hidden />
                <span className="sr-only">{t('behind by')} </span>
                {behind}
              </span>
            )}
            {ahead > 0 && (
              <span className={styles.ahead}>
                <ArrowUp size={11} aria-hidden />
                <span className="sr-only">{t('ahead by')} </span>
                {ahead}
              </span>
            )}
            <span>
              {t('{count} {count:change|changes}', {
                count: changes.filter(({ own }) => own).length,
              })}
            </span>
          </>
        )}
      </StatusButton>
    </>
  );
}
