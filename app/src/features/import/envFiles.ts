import { create } from 'zustand';
import type { WatchedEnvFile } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { useSession } from '@/state/session';
import { nodeOf } from '@/state/tree';
import { toast } from '@/ui/toast';
import { undoImport } from './state';

/** The `.env` files environments of this workspace follow. */
export const useEnvFiles = create<{ files: WatchedEnvFile[] }>(() => ({ files: [] }));

export const fileNameOf = (path: string): string => path.split(/[\\/]/).at(-1) ?? path;

async function load(): Promise<void> {
  const isHere = whileHere();
  const before = useEnvFiles.getState().files;
  const files = (await call('envFile.list').catch(() => null)) ?? [];
  if (!isHere()) return;
  useEnvFiles.setState({ files });
  for (const file of files) {
    const old = before.find(({ environment }) => environment === file.environment);
    // If it differs right at startup the mark in the status bar is enough, without interrupting.
    if (old?.state === 'same' && file.state === 'changed') announce(file);
  }
}

function announce({ environment, path }: WatchedEnvFile): void {
  toast(t('{file} has changed', { file: fileNameOf(path) }), {
    description: t('The environment “{name}” still has the old values.', {
      name: nodeOf(environment)?.name ?? '',
    }),
    action: { label: t('Update'), run: () => void updateFromFile(environment) },
  });
}

/** Takes the new values from the file. Returns `true` when done. */
export async function updateFromFile(environment: string): Promise<boolean> {
  const done = await attempt(t('Could not update'), () => call('envFile.update', { environment }));
  if (!done) return false;
  await load();
  toast(
    t('Updated {count} {count:variable|variables} of “{name}”', {
      count: done.changes,
      name: nodeOf(environment)?.name ?? '',
    }),
    { kind: 'ok', action: { label: t('Undo'), run: () => void undoImport(done) } },
  );
  return true;
}

export async function stopWatching(environment: string): Promise<void> {
  await attempt(t('Could not stop watching'), async () => {
    await call('envFile.forget', { environment });
    await load();
  });
}

onEngine('envFilesChanged', () => void load());
onEngine('resync', () => void load());
// Some drives report no file changes, so returning to the window asks once more.
window.addEventListener('focus', () => {
  if (useEnvFiles.getState().files.length) void load();
});
useSession.subscribe(({ workspace }, before) => {
  if (workspace?.id === before.workspace?.id) return;
  useEnvFiles.setState({ files: [] });
  if (workspace) void load();
});
