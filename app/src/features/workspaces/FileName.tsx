import { FilePenLine } from 'lucide-react';
import { MANIFEST } from '@/brand/name';
import type { WorkspaceInfo } from '@/engine/api';
import { t } from '@/i18n';
import { renameManifest } from '@/state/session';
import { Button } from '@/ui/Button';
import { confirm } from '@/ui/dialogs';
import { toast, toastError } from '@/ui/toast';
import styles from './WorkspaceSettings.module.css';

async function rename({ id, manifest }: WorkspaceInfo): Promise<void> {
  const agreed = await confirm({
    title: t('Rename the workspace file?'),
    message: t(
      "{old} becomes {manifest}, and the scan list moves with it. Teammates on a version from before the rename can't open this workspace once they get the change.",
      { old: manifest },
    ),
    confirmLabel: t('Rename file'),
  });
  if (!agreed) return;
  try {
    await renameManifest(id);
    toast(t('Renamed to {manifest}'), { kind: 'ok' });
  } catch (error) {
    toastError(t("Couldn't rename the file"), error);
  }
}

/** Offered only while the folder still carries the file name from before the app was renamed. */
export function FileName({ workspace }: { workspace: WorkspaceInfo }) {
  const { manifest } = workspace;
  if (manifest === MANIFEST) return null;
  return (
    <section className={styles.part}>
      <h3 className={styles.heading}>{t('Workspace file')}</h3>
      <div className={styles.buttons}>
        <span className={styles.path}>{manifest}</span>
        <Button icon={FilePenLine} onClick={() => void rename(workspace)}>
          {t('Rename to {manifest}…')}
        </Button>
      </div>
      <p className={styles.hint}>
        {t(
          'The folder still uses the name from before the app was renamed. It works as it is, and teammates on an older version can open it until you rename it.',
        )}
      </p>
    </section>
  );
}
