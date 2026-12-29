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
import { reachButtonsByTab, watchRegions } from './regions';
import { contributions } from './registry';
import { Safe, tellBrokenDialog } from './Safe';
import { dismissBoot, Starting } from './Starting';
import { listenForShortcuts } from './shortcuts';
import { Welcome } from './Welcome';
import { Window } from './Window';

export function App() {
  const language = useSettings((settings) => settings.language);
  const isStarting = useSession((state) => state.phase === 'starting');
  const workspace = useSession((state) => state.workspace?.id);
  // biome-ignore lint/correctness/useExhaustiveDependencies: this workspace's "Undo" pressed in another would edit the wrong place
  useEffect(() => closeActions, [workspace]);
  useEffect(listenForShortcuts, []);
  useEffect(watchRegions, []);
  useEffect(reachButtonsByTab, []);
  useEffect(keepMenuBar, []);
  useEffect(keepDropsInside, []);
  useEffect(() => {
    if (isStarting) return;
    dismissBoot();
    platform.ready();
  }, [isStarting]);
  return (
    <TooltipProvider delay={450} closeDelay={0}>
      {/* Changing language redraws everything, because text is taken at render time. */}
      <Fragment key={language}>
        <Screen />
        {contributions('hosts').map(({ id, component: Host }) => (
          <Safe key={id} place={`host:${id}`} small>
            <Host />
          </Safe>
        ))}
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
  if (phase === 'starting') return <Starting />;
  return (
    <div className={styles.blank}>
      <EmptyState
        icon={CircleAlert}
        title={t("The app couldn't start")}
        actions={<Button onClick={() => void start()}>{t('Try again')}</Button>}
      >
        {problem}
      </EmptyState>
    </div>
  );
}
