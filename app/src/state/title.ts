import { platform } from '@/platform';
import { useSession } from './session';

useSession.subscribe(({ workspace }, before) => {
  if (workspace?.name !== before.workspace?.name) platform.setTitle(workspace?.name ?? null);
});
