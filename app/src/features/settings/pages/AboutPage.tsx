import { UpdateLines } from '@/features/updates/UpdateLines';
import { t } from '@/i18n';
import { useSession } from '@/state/session';
import { Block } from '../Line';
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
          <dd>{app.version}</dd>
          <dt>{t('Hệ điều hành')}</dt>
          <dd>{SYSTEMS[app.platform] ?? app.platform}</dd>
        </dl>
      </Block>
      <UpdateLines />
    </>
  );
}
