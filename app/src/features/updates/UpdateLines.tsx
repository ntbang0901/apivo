import { Block, FlagLine, Group } from '@/features/settings/Line';
import { t } from '@/i18n';
import { canUpdate } from './state';
import styles from './UpdateLines.module.css';
import { UpdatePanel } from './UpdatePanel';

/** Phần cập nhật trong trang Giới thiệu. */
export function UpdateLines() {
  if (!canUpdate()) return null;
  return (
    <Group title={t('App updates')}>
      <Block title={t('Check for a new version')}>
        <UpdatePanel />
      </Block>
      <div className={styles.after}>
        <FlagLine
          of="checkUpdates"
          hint={t(
            'Asks GitHub when the app opens and every few hours, and sends nothing about you or your workspaces. Updates are only downloaded when you choose to.',
          )}
        />
      </div>
    </Group>
  );
}
