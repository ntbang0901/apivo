import { t } from '@/i18n';
import { platform } from '@/platform';
import { useSession } from '@/state/session';
import { toStored } from './files';

export const useRoot = () => useSession(({ workspace }) => workspace?.path ?? '');

/** Asks the user to choose files, returning paths as they will be written into the workspace. */
export function usePickFiles(): (many: boolean) => Promise<string[]> {
  const root = useRoot();
  return async (many) => {
    const files = await platform.pickFiles({ title: t('Choose files to send'), start: root, many });
    return files.map((file) => toStored(file, root));
  };
}
