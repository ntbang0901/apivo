import { FileStack, FolderInput, type LucideIcon, SendHorizontal } from 'lucide-react';
import { t } from '@/i18n';
import { runCommand } from '@/shell/registry';
import { startCreating } from '@/shell/workspaces';
import { useSession } from '@/state/session';
import { closeIntro, goTo } from '../state';
import styles from './steps.module.css';

interface Way {
  id: string;
  icon: LucideIcon;
  title: string;
  about: string;
  run: () => void;
}

/** Đang ở trong một workspace thì nhập thẳng vào đó, chưa thì tạo workspace để nhận dữ liệu. */
function bring(command: 'import.migrate' | 'import.open'): void {
  if (useSession.getState().phase !== 'open') {
    void startCreating('import', command);
    return;
  }
  closeIntro();
  runCommand(command);
}

function ways(): Way[] {
  return [
    {
      id: 'postman',
      icon: FolderInput,
      title: 'Postman',
      about: t('Đưa collection và môi trường sang, có hướng dẫn từng bước.'),
      run: () => bring('import.migrate'),
    },
    {
      id: 'other',
      icon: FileStack,
      title: t('App khác hoặc file đặc tả'),
      about: t('Insomnia, Bruno, Hoppscotch, file OpenAPI, lệnh curl.'),
      run: () => bring('import.open'),
    },
    {
      id: 'fresh',
      icon: SendHorizontal,
      title: t('Bắt đầu mới'),
      about: t('Chưa có gì cần mang sang. Gửi một request ngay.'),
      run: () => goTo(3),
    },
  ];
}

export function Origin() {
  return (
    <div className={styles.ways}>
      {ways().map(({ id, icon: Icon, title, about, run }, at) => (
        <button
          key={id}
          type="button"
          className={styles.way}
          data-first-focus={at === 0 || undefined}
          onClick={run}
        >
          <Icon size={22} strokeWidth={1.6} aria-hidden />
          <span className={styles.wayTitle}>{title}</span>
          <span className={styles.wayAbout}>{about}</span>
        </button>
      ))}
    </div>
  );
}
