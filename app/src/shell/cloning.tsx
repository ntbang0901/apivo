import { useEffect, useRef, useState } from 'react';
import type { CloneStage } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { createWorkspace, openWorkspace } from '@/state/session';
import { lastPart } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { confirm, openDialog } from '@/ui/dialogs';
import styles from './CreateWorkspace.module.css';

/** One clone of a repository, stoppable midway. */
export function useClone() {
  const [job, setJob] = useState<string | null>(null);
  const running = useRef<string | null>(null);
  const stopped = useRef(false);
  return {
    job,
    begin(): string {
      const id = crypto.randomUUID();
      running.current = id;
      stopped.current = false;
      setJob(id);
      return id;
    },
    end(): void {
      running.current = null;
      setJob(null);
    },
    stop(): void {
      if (!running.current) return;
      stopped.current = true;
      void call('workspace.stopClone', { job: running.current });
    },
    isStopped: () => stopped.current,
  };
}

/** Clones a repository then opens a workspace inside. With several it asks, with none it offers to create. */
export async function cloneInto(url: string, target: string, job: string): Promise<void> {
  const { path, workspaces } = await call('workspace.clone', { url, path: target, job });
  const [first] = workspaces;
  if (!first) {
    const agreed = await confirm({
      title: t('No workspace in this repository yet'),
      message: t('Cloned to {path}. Create a workspace right there?', { path }),
      confirmLabel: t('Create workspace'),
    });
    if (agreed) await createWorkspace(path, lastPart(path));
    return;
  }
  const chosen =
    workspaces.length === 1
      ? first
      : await openDialog<string>((close) => (
          <Choose root={path} paths={workspaces} close={close} />
        ));
  if (chosen) await openWorkspace(chosen);
}

interface ChooseProps {
  root: string;
  paths: string[];
  close: (path?: string) => void;
}

function Choose({ root, paths, close }: ChooseProps) {
  return (
    <Dialog
      title={t('Workspaces in this repository: {count}', { count: paths.length })}
      description={t('Choose the one to open. You can open the others later with Open folder.')}
      onClose={() => close()}
    >
      {paths.map((path) => (
        <Button key={path} onClick={() => close(path)}>
          {path.slice(root.length + 1) || lastPart(path)}
        </Button>
      ))}
    </Dialog>
  );
}

const STAGES: Record<CloneStage, () => string> = {
  receiving: () => t('Downloading'),
  unpacking: () => t('Unpacking files'),
};

export function CloneProgress({ job, onStop }: { job: string; onStop: () => void }) {
  const [now, setNow] = useState<{ stage: CloneStage; percent: number } | null>(null);
  useEffect(
    () =>
      onEngine('cloneProgress', (event) => {
        if (event.job === job) setNow(event);
      }),
    [job],
  );
  const percent = now?.percent ?? 0;
  return (
    <div className={styles.progress}>
      <div
        role="progressbar"
        aria-label={t('Clone progress')}
        aria-valuenow={percent}
        className={styles.bar}
      >
        <div className={styles.fill} style={{ transform: `scaleX(${percent / 100})` }} />
      </div>
      <span className={styles.stage} role="status">
        {now ? `${STAGES[now.stage]()} ${percent}%` : t('Connecting to the server…')}
      </span>
      <Button onClick={onStop}>{t('Stop')}</Button>
    </div>
  );
}
