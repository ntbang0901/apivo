import type { Look, WorkspaceInfo } from '@/engine/api';
import { wearLook } from '@/styles/look';
import { useSession } from './session';

/** Màu đang có hiệu lực: màu của riêng máy này thắng màu chung trong file. */
export const lookOf = ({ ownLook, sharedLook }: WorkspaceInfo): Look | null =>
  ownLook ?? sharedLook;

useSession.subscribe(({ workspace }, before) => {
  if (workspace !== before.workspace) wearLook(workspace && lookOf(workspace));
});
