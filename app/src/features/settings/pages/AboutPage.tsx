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
          'An API client that runs entirely on your machine. No account, and no data sent anywhere.',
        )}
      </p>
      <Block title={t('Version')}>
        <dl className={`${styles.facts} selectable`}>
          <dt>{t('Version')}</dt>
          <dd>{shownVersion(app.version)}</dd>
          <dt>{t('Operating system')}</dt>
          <dd>{SYSTEMS[app.platform] ?? app.platform}</dd>
          <dt>{t('License')}</dt>
          <dd>Apache License 2.0</dd>
        </dl>
      </Block>
      <UpdateLines />
      <Group title={t('Report a problem')}>
        <Line
          title={t('Diagnostics')}
          hint={t(
            'App version, operating system and app log, ready to paste into a bug report. Requests, addresses and folders are left out.',
          )}
        >
          <Button onClick={() => void copyDiagnostics()}>{t('Copy')}</Button>
        </Line>
      </Group>
    </>
  );
}
