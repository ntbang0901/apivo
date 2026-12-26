import { CircleAlert } from 'lucide-react';
import { Fragment, useEffect } from 'react';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { start, useSession } from '@/state/session';
import { useSettings } from '@/state/settings';
import { Button } from '@/ui/Button';
import { DialogHost } from '@/ui/dialogs';
import { EmptyState } from '@/ui/Notice';
import { TooltipProvider } from '@/ui/Tooltip';
import { closeActions, ToastHost } from '@/ui/toast';
import styles from './App.module.css';
import { DropOverlay } from './DropOverlay';
import { keepDropsInside } from './drops';
import { keepMenuBar } from './menuBar';
import { Opening } from './Opening';
import { reachButtonsByTab, watchRegions } from './regions';
import { tellBrokenDialog } from './Safe';
import { listenForShortcuts } from './shortcuts';
import { Welcome } from './Welcome';
import { Window } from './Window';

export function App() {
  const language = useSettings((settings) => settings.language);
  const isStarting = useSession((state) => state.phase === 'starting');
  const workspace = useSession((state) => state.workspace?.id);
  // biome-ignore lint/correctness/useExhaustiveDependencies: "Hoàn tác" của workspace này mà bấm ở workspace kia là sửa nhầm chỗ
  useEffect(() => closeActions, [workspace]);
  useEffect(listenForShortcuts, []);
  useEffect(watchRegions, []);
  useEffect(reachButtonsByTab, []);
  useEffect(keepMenuBar, []);
  useEffect(keepDropsInside, []);
  useEffect(() => {
    if (!isStarting) platform.ready();
  }, [isStarting]);
  return (
    <TooltipProvider delay={450} closeDelay={0}>
      {/* Đổi ngôn ngữ thì vẽ lại tất cả, vì chữ được lấy ngay lúc vẽ. */}
      <Fragment key={language}>
        <Screen />
        <DialogHost onBroken={tellBrokenDialog} />
        <DropOverlay />
      </Fragment>
      <ToastHost />
    </TooltipProvider>
  );
}

function Screen() {
  const { phase, problem } = useSession();
  if (phase === 'open') return <Window />;
  if (phase === 'welcome') return <Welcome />;
  if (phase === 'starting') {
    return (
      <div className={styles.waiting}>
        <Opening />
      </div>
    );
  }
  return (
    <div className={styles.blank}>
      <EmptyState
        icon={CircleAlert}
        title={t('Không mở được app')}
        actions={<Button onClick={() => void start()}>{t('Thử lại')}</Button>}
      >
        {problem}
      </EmptyState>
    </div>
  );
}
