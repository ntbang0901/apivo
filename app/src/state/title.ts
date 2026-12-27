import { platform } from '@/platform';
import { useSession, workspaceTitle } from './session';

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.name !== before.workspace?.name) {
    platform.setTitle(workspace && workspaceTitle(workspace));
  }
});
