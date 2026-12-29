import { create } from 'zustand';
import type { KnownWorkspace, WorkspaceDetails } from '@/engine/api';
import { call } from '@/engine/client';
import { onEngine } from './events';

/** Every workspace this machine knows, recently opened first, archived ones included. */
export const useKnown = create<{ list: KnownWorkspace[] }>(() => ({ list: [] }));

let asked = 0;

export async function loadKnown(): Promise<void> {
  const mine = ++asked;
  const list = await call('workspace.list');
  // An earlier answer arriving late is stale.
  if (mine === asked) useKnown.setState({ list });
}

const refresh = () => void loadKnown().catch(() => {});
onEngine('workspacesChanged', refresh);
onEngine('resync', refresh);

/** The ones in use: starred first, then recently opened. */
export const inUse = (list: KnownWorkspace[]): KnownWorkspace[] =>
  list
    .filter(({ archivedAt }) => archivedAt === null)
    .toSorted((a, b) => Number(b.starred) - Number(a.starred));

/** Figures inside each workspace. Knowing them means reading the whole folder, so only ask where shown. */
export const useDetails = create<Record<string, WorkspaceDetails | null>>(() => ({}));

/** `null` when unreadable; the list itself says what is wrong with the folder. */
export async function loadDetails(id: string): Promise<void> {
  useDetails.setState({ [id]: await call('workspace.details', { id }).catch(() => null) });
}

/** The end of the path, for narrow spots or suggested names. */
export const lastPart = (path: string): string => path.split(/[\\/]/).findLast(Boolean) ?? path;
