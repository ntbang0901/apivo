import type { KnownWorkspace, WorkspaceInfo } from '@/engine/api';
import { useSession } from '@/state/session';
import { useDetails, useKnown } from '@/state/workspaces';

export const known = (id: string, change: Partial<KnownWorkspace> = {}): KnownWorkspace => ({
  id,
  name: id,
  path: `/du-an/${id}`,
  openedAt: 0,
  starred: false,
  archivedAt: null,
  presence: 'ready',
  problem: null,
  branch: null,
  look: null,
  ...change,
});

/** Những workspace máy này đã biết. Cái đầu đang mở. */
export function fillKnown(list: KnownWorkspace[], change: Partial<WorkspaceInfo> = {}): void {
  const [first] = list;
  useKnown.setState({ list });
  useDetails.setState({}, true);
  if (!first) return;
  const { id, name, path } = first;
  useSession.setState({
    phase: 'open',
    workspace: {
      id,
      name,
      path,
      description: '',
      environment: null,
      sharedLook: null,
      ownLook: null,
      ...change,
    },
  });
}
