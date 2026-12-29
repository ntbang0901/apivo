import { Minimize2 } from 'lucide-react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useSession, workspaceTitle } from '@/state/session';
import { Button } from '@/ui/Button';
import styles from './FocusBar.module.css';
import { toggleFocusMode } from './layout';
import { useShortcut } from './shortcuts';

/**
 * Replaces the title bar in focus mode: the window can still be dragged and the way out is always visible.
 */
export function FocusBar() {
  const workspace = useSession((state) => state.workspace);
  return (
    <header
      className={styles.bar}
      data-region="title"
      data-tauri-drag-region="deep"
      data-traffic-lights={platform.hasTrafficLights || undefined}
    >
      <span className={styles.name}>{workspaceTitle(workspace)}</span>
      <Button
        size="sm"
        variant="ghost"
        icon={Minimize2}
        shortcut={useShortcut('view.focus')}
        onClick={toggleFocusMode}
      >
        {t('Exit focus mode')}
      </Button>
    </header>
  );
}
