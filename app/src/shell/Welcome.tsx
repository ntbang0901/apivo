import { FolderOpen, GraduationCap, Plus, Star, X } from 'lucide-react';
import type { KnownWorkspace } from '@/engine/api';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { platform } from '@/platform';
import { openWorkspace, useSession } from '@/state/session';
import { inUse, useKnown } from '@/state/workspaces';
import { Button, IconButton } from '@/ui/Button';
import { ContextMenu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import styles from './Welcome.module.css';
import { WorkspaceMark } from './WorkspaceMark';
import { forget, locate, workspaceMenu } from './workspaceActions';
import { pickAndOpen, startCreating } from './workspaces';

export function Welcome() {
  const problem = useSession((state) => state.problem);
  const list = inUse(useKnown((state) => state.list));
  return (
    <main className={styles.page}>
      <div
        className={styles.drag}
        data-tauri-drag-region={platform.hasTrafficLights || undefined}
      />
      <div className={styles.card}>
        <header className={styles.header}>
          <span className={styles.stamp} aria-hidden>
            s1
          </span>
          <div>
            <h1 className={styles.name}>s1post</h1>
            <p className={styles.about}>
              {t('Gửi request, viết test, lưu mọi thứ thành file trên máy bạn.')}
            </p>
          </div>
        </header>
        {problem && <Banner kind="error">{problem}</Banner>}
        <div className={styles.actions}>
          <Button variant="primary" icon={Plus} onClick={() => void startCreating()}>
            {t('Tạo workspace')}
          </Button>
          <Button icon={FolderOpen} onClick={() => void pickAndOpen()}>
            {t('Mở thư mục')}
          </Button>
          <Button icon={GraduationCap} onClick={() => void startCreating('playground')}>
            {t('Học thử')}
          </Button>
        </div>
        {list.length > 0 && <Recent list={list} />}
      </div>
    </main>
  );
}

function Recent({ list }: { list: KnownWorkspace[] }) {
  return (
    <section aria-labelledby="recent">
      <h2 id="recent" className={styles.heading}>
        {t('Mở gần đây')}
      </h2>
      <ul className={styles.list}>
        {list.map((known) => (
          <Item key={known.id} known={known} />
        ))}
      </ul>
    </section>
  );
}

function Item({ known }: { known: KnownWorkspace }) {
  const { name, path, openedAt, starred, look, presence } = known;
  const isMissing = presence === 'missing';
  return (
    <ContextMenu items={() => workspaceMenu(known)}>
      <li className={styles.item}>
        <button
          type="button"
          className={styles.open}
          onClick={() => void (isMissing ? locate(known) : openWorkspace(path))}
        >
          <WorkspaceMark name={name} look={look} />
          <span className={styles.title}>
            <span>{name}</span>
            {starred && <Star size={12} aria-label={t('Có sao')} />}
          </span>
          <span className={styles.path}>{path}</span>
          <span className={styles.when}>
            {isMissing ? (
              <span className={styles.missing}>{t('Không thấy, bấm để tìm lại')}</span>
            ) : (
              formatAgo(openedAt)
            )}
          </span>
        </button>
        <IconButton
          label={t('Bỏ khỏi danh sách, không xóa file')}
          icon={X}
          size="sm"
          onClick={() => void forget(known)}
        />
      </li>
    </ContextMenu>
  );
}
