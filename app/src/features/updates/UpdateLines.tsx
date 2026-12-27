import { Block, FlagLine, Group } from '@/features/settings/Line';
import { t } from '@/i18n';
import { canUpdate } from './state';
import styles from './UpdateLines.module.css';
import { UpdatePanel } from './UpdatePanel';

/** Phần cập nhật trong trang Giới thiệu. */
export function UpdateLines() {
  if (!canUpdate()) return null;
  return (
    <Group title={t('Cập nhật app')}>
      <Block title={t('Tìm bản mới')}>
        <UpdatePanel />
      </Block>
      <div className={styles.after}>
        <FlagLine
          of="checkUpdates"
          hint={t(
            'Hỏi GitHub lúc mở app và vài giờ một lần, không gửi gì về bạn hay workspace. Bản mới chỉ được tải khi bạn bấm.',
          )}
        />
      </div>
    </Group>
  );
}
