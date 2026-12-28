import { shownVersion } from '@/brand/name';
import { UpdateLines } from '@/features/updates/UpdateLines';
import { t } from '@/i18n';
import { copyDiagnostics } from '@/state/mishaps';
import { useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Block, Group, Line } from '../Line';
import styles from './pages.module.css';

const SYSTEMS: Record<string, string> = { macos: 'macOS', windows: 'Windows', linux: 'Linux' };

export function AboutPage() {
  const app = useSession((state) => state.app);
  if (!app) return null;
  return (
    <>
      <p>
        {t(
          'App gọi API chạy hoàn toàn trên máy của bạn. Không tài khoản, không gửi số liệu đi đâu.',
        )}
      </p>
      <Block title={t('Phiên bản')}>
        <dl className={`${styles.facts} selectable`}>
          <dt>{t('Phiên bản')}</dt>
          <dd>{shownVersion(app.version)}</dd>
          <dt>{t('Hệ điều hành')}</dt>
          <dd>{SYSTEMS[app.platform] ?? app.platform}</dd>
          <dt>{t('Giấy phép')}</dt>
          <dd>Apache License 2.0</dd>
        </dl>
      </Block>
      <UpdateLines />
      <Group title={t('Báo lỗi')}>
        <Line
          title={t('Thông tin chẩn đoán')}
          hint={t(
            'Phiên bản, hệ điều hành và nhật ký của app, để dán vào nơi báo lỗi. Không có request, địa chỉ hay thư mục nào.',
          )}
        >
          <Button onClick={() => void copyDiagnostics()}>{t('Sao chép')}</Button>
        </Line>
      </Group>
    </>
  );
}
