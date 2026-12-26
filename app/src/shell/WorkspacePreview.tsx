import { ExternalLink, FolderOpen, FolderSearch, ListX, Star, StarOff } from 'lucide-react';
import { type ReactNode, useEffect } from 'react';
import type { KnownWorkspace } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { platform } from '@/platform';
import { loadDetails, useDetails } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { WorkspaceMark } from './WorkspaceMark';
import styles from './WorkspacePreview.module.css';
import { forget, isCurrent, locate, setStar } from './workspaceActions';

/** Lướt nhanh qua cả danh sách thì không đọc từng thư mục. */
const PAUSE = 120;

interface Props {
  known: KnownWorkspace;
  onOpen: (apart: boolean) => void;
  /** Phím mũi tên trái đưa người dùng về ô tìm. */
  onBack: () => void;
  /** Việc vừa chọn cần thấy cửa sổ, nên khung này phải đóng. */
  onLeave: () => void;
}

export function WorkspacePreview({ known, onOpen, onBack, onLeave }: Props) {
  const { id, name, path, look, openedAt, starred, presence, branch } = known;
  const details = useDetails((state) => state[id]);
  const isMissing = presence === 'missing';
  const isBroken = presence === 'broken';
  const isWhole = !isMissing && !isBroken;
  useEffect(() => {
    if (!isWhole) return;
    const timer = setTimeout(() => void loadDetails(id), PAUSE);
    return () => clearTimeout(timer);
  }, [id, isWhole]);
  const number = (key: 'collections' | 'requests' | 'environments' | 'changes') => {
    if (details === undefined) return '…';
    const value = details?.[key] ?? null;
    return value === null ? '—' : formatNumber(value);
  };
  return (
    <section
      className={styles.preview}
      aria-label={t('Xem trước {name}', { name })}
      onKeyDown={(event) => {
        const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
        const buttons = [...event.currentTarget.querySelectorAll('button')];
        const index = buttons.indexOf(event.target as HTMLButtonElement);
        if (event.key === 'ArrowLeft') onBack();
        else if (step) buttons.at((index + step) % buttons.length)?.focus();
        else return;
        event.preventDefault();
      }}
    >
      <header className={styles.header}>
        <WorkspaceMark name={name} look={look} size="md" />
        <h3 className={styles.name}>{name}</h3>
      </header>
      <p className={`mono selectable ${styles.path}`}>{path}</p>
      {isMissing && (
        <p className={styles.missing}>
          {t('Không thấy thư mục này nữa. Có thể nó đã bị dời đi, đổi tên hoặc xóa.')}
        </p>
      )}
      {isBroken && (
        <p className={styles.missing}>
          {t('Chưa mở được vì file s1post.yaml bị hỏng. Hãy sửa file đó rồi mở lại.')}
        </p>
      )}
      {isWhole && (
        <dl className={styles.facts}>
          <Fact name={t('Dùng lần cuối')}>{formatAgo(openedAt)}</Fact>
          <Fact name={t('Collection')}>{number('collections')}</Fact>
          <Fact name={t('Request')}>{number('requests')}</Fact>
          <Fact name={t('Môi trường')}>{number('environments')}</Fact>
          {branch && <Fact name={t('Nhánh Git')}>{branch}</Fact>}
          {branch && <Fact name={t('File chưa commit')}>{number('changes')}</Fact>}
        </dl>
      )}
      <div className={styles.actions}>
        {isMissing ? (
          <>
            <Button
              icon={FolderSearch}
              onClick={() => {
                onLeave();
                void locate(known);
              }}
            >
              {t('Tìm lại thư mục…')}
            </Button>
            <Button icon={ListX} onClick={() => void forget(known)}>
              {t('Bỏ khỏi danh sách')}
            </Button>
          </>
        ) : (
          <>
            {!isCurrent(known) && (
              <Button variant="primary" onClick={() => onOpen(false)}>
                {t('Mở')}
              </Button>
            )}
            {isWhole && platform.openWindow && (
              <Button icon={ExternalLink} onClick={() => onOpen(true)}>
                {t('Mở ở cửa sổ mới')}
              </Button>
            )}
            <Button icon={FolderOpen} onClick={() => void platform.reveal(path)}>
              {t('Xem trong thư mục')}
            </Button>
          </>
        )}
        <Button icon={starred ? StarOff : Star} onClick={() => void setStar(known, !starred)}>
          {starred ? t('Bỏ sao') : t('Gắn sao')}
        </Button>
      </div>
    </section>
  );
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div>
      <dt>{name}</dt>
      <dd>{children}</dd>
    </div>
  );
}
