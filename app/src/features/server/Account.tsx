import type { call } from '@/engine/client';
import { openChangePassword } from '@/features/parts/PasswordDialog';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Heading } from './Parts';
import styles from './server.module.css';
import { roleName } from './words';

interface Props {
  server: string;
  name: string;
  account: Awaited<ReturnType<typeof call<'remote.account'>>>;
}

export function Account({ server, name, account }: Props) {
  return (
    <>
      <Heading title={t('My account')} />
      <dl className={styles.facts}>
        <dt>{t('Name')}</dt>
        <dd>{account.name}</dd>
        <dt>{t('Username')}</dt>
        <dd>{account.login}</dd>
        <dt>{t('Role')}</dt>
        <dd>{roleName(account.role)}</dd>
      </dl>
      <div className={styles.actions}>
        <Button onClick={() => void openChangePassword({ id: server, name })}>
          {t('Change password…')}
        </Button>
      </div>
    </>
  );
}
