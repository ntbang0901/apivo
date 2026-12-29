import type { Look, WorkspaceInfo } from '@/engine/api';
import { wearLook } from '@/styles/look';
import { useSession } from './session';

/** The color in effect: this machine's own beats the shared one in the file. */
export const lookOf = ({ ownLook, sharedLook }: WorkspaceInfo): Look | null =>
  ownLook ?? sharedLook;

useSession.subscribe(({ workspace }, before) => {
  if (workspace !== before.workspace) wearLook(workspace && lookOf(workspace));
});
