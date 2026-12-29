import type { KnownWorkspace } from '@/engine/api';
import { useSession } from '@/state/session';
import { inUse, useKnown } from '@/state/workspaces';

/** Other workspaces on this machine, to copy to, copy from or restore into. */
export function useOtherWorkspaces(): KnownWorkspace[] {
  const current = useSession((state) => state.workspace?.id);
  const list = useKnown((state) => state.list);
  return inUse(list).filter(({ id, presence }) => id !== current && presence !== 'missing');
}

export const workspaceName = (id: string): string =>
  useKnown.getState().list.find((one) => one.id === id)?.name ?? '';
