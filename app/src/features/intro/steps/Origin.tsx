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

/** Inside a workspace it imports straight into it, otherwise creates one to receive the data. */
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
      about: t('Bring your collections and environments over, step by step.'),
      run: () => bring('import.migrate'),
    },
    {
      id: 'other',
      icon: FileStack,
      title: t('Another app or an API description'),
      about: t('Insomnia, Bruno, Hoppscotch, OpenAPI files, cURL commands.'),
      run: () => bring('import.open'),
    },
    {
      id: 'fresh',
      icon: SendHorizontal,
      title: t('Start fresh'),
      about: t('Nothing to bring over. Send a request now.'),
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
