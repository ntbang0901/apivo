import { FolderOpen, Plus, X } from 'lucide-react';
import { call } from '@/engine/client';
import { formatDate, t } from '@/i18n';
import { platform } from '@/platform';
import { openWorkspace, useSession } from '@/state/session';
import { Button, IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import styles from './Welcome.module.css';
import { pickAndOpen, startCreating } from './workspaces';

export function Welcome() {
  const { recent, problem } = useSession();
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
        </div>
        {recent.length > 0 && <Recent />}
      </div>
    </main>
  );
}

function Recent() {
  const recent = useSession((state) => state.recent);
  const forget = async (id: string) => {
    await call('workspace.forget', { id });
    useSession.setState({ recent: recent.filter((workspace) => workspace.id !== id) });
  };
  return (
    <section aria-labelledby="recent">
      <h2 id="recent" className={styles.heading}>
        {t('Mở gần đây')}
      </h2>
      <ul className={styles.list}>
        {recent.map(({ id, name, path, openedAt }) => (
          <li key={id} className={styles.item}>
            <button type="button" className={styles.open} onClick={() => void openWorkspace(path)}>
              <span className={styles.title}>{name}</span>
              <span className={styles.path}>{path}</span>
              <span className={styles.when}>{formatDate(openedAt, { dateStyle: 'medium' })}</span>
            </button>
            <IconButton
              label={t('Bỏ khỏi danh sách, không xóa file')}
              icon={X}
              size="sm"
              onClick={() => void forget(id)}
            />
          </li>
        ))}
      </ul>
    </section>
  );
}
