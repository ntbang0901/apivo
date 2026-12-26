import { ExternalLink, FileCode, GitCompare, RotateCcw } from 'lucide-react';
import { useEffect, useState } from 'react';
import { call } from '@/engine/client';
import { DiffView } from '@/features/parts/changes/DiffView';
import { openFile } from '@/features/parts/openFile';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { Safe } from '@/shell/Safe';
import { openItem, type TabData } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { Banner, EmptyState } from '@/ui/Notice';
import { discard } from './actions';
import styles from './git.module.css';
import { refresh, useGit } from './state';

/** Một mục đã đổi gì so với commit gần nhất. */
export function DiffTab({ tab }: { tab: TabData }) {
  const [reveal, setReveal] = useState(false);
  const change = useGit((state) => state.status?.changes.find(({ key }) => key === tab.id));
  const reads = useGit((state) => state.reads);
  useEffect(() => void refresh(), []);
  const { value, problem } = useRefreshed(change ? `${tab.id} ${reveal} ${reads}` : null, () =>
    call('git.diff', { key: tab.id, reveal }),
  );
  if (!change) {
    return reads ? (
      <EmptyState icon={GitCompare} title={t('Không còn thay đổi nào ở mục này')}>
        {t('Nó đã được commit, được bỏ, hoặc file đã trở về như cũ.')}
      </EmptyState>
    ) : null;
  }
  const [path] = change.paths;
  return (
    <div className={styles.tab}>
      <div className={styles.tabHead}>
        <h2 className={styles.title}>
          <ItemName name={change.name} />
        </h2>
        <span className={styles.path}>{change.paths.join(' ← ')}</span>
        <div className={styles.tabActions}>
          {value?.hidden || reveal ? (
            <label className={styles.check}>
              <input type="checkbox" checked={reveal} onChange={() => setReveal(!reveal)} />
              {t('Hiện giá trị bí mật')}
            </label>
          ) : null}
          {change.item && change.action !== 'removed' && (
            <Button size="sm" icon={ExternalLink} onClick={() => openItem(change.item ?? '')}>
              {t('Mở§nút')}
            </Button>
          )}
          {path && change.action !== 'removed' && (
            <Button size="sm" icon={FileCode} onClick={() => openFile(path)}>
              {t('Sửa file')}
            </Button>
          )}
          {change.item && (
            <Button size="sm" icon={RotateCcw} onClick={() => void discard([change])}>
              {t('Bỏ thay đổi')}
            </Button>
          )}
        </div>
      </div>
      {change.broken && (
        <Banner kind="warn">{t('File đang hỏng nên chỉ so được theo dòng chữ.')}</Banner>
      )}
      {problem && <Banner kind="error">{problem}</Banner>}
      {value && (
        <Safe place="git diff">
          <DiffView
            parts={change.parts}
            before={{ title: t('Commit gần nhất'), text: value.old }}
            after={{ title: t('Đang có'), text: value.new }}
            language={value.yaml ? 'yaml' : 'text'}
          />
        </Safe>
      )}
    </div>
  );
}

export function DiffLabel({ tab }: { tab: TabData }) {
  const name = useGit((state) => state.status?.changes.find(({ key }) => key === tab.id)?.name);
  return (
    <>
      <GitCompare size={14} aria-hidden />
      <span className={styles.tabName}>{name === undefined ? t('Thay đổi') : namedOr(name)}</span>
    </>
  );
}
