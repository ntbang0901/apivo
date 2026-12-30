import type { call } from '@/engine/client';
import { openChangePassword } from '@/features/parts/PasswordDialog';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { setEmail } from './email';
import { Heading } from './Parts';
import styles from './server.module.css';
import { newRecoveryCodes, turnOffTwoFactor, turnOnTwoFactor } from './TwoFactor';
import { roleName } from './words';

interface Props {
  server: string;
  name: string;
  account: Awaited<ReturnType<typeof call<'remote.account'>>>;
  changed: () => void;
}

/** Below this many, running out is near enough to say so. */
const FEW_CODES = 3;

export function Account({ server, name, account, changed }: Props) {
  const then = (work: Promise<boolean>) => void work.then((done) => done && changed());
  return (
    <>
      <Heading title={t('My account')} />
      <dl className={`${styles.facts} selectable`}>
        <dt>{t('Name')}</dt>
        <dd>{account.name}</dd>
        <dt>{t('Username')}</dt>
        <dd>{account.login}</dd>
        <dt>{t('Role')}</dt>
        <dd>{roleName(account.role)}</dd>
        {account.sendsMail && (
          <>
            <dt>{t('Email')}</dt>
            <dd>{account.email ?? t('Not set§email')}</dd>
          </>
        )}
        <dt>{t('Two-factor sign-in')}</dt>
        <dd>{account.twoFactor ? t('On§setting') : t('Off§setting')}</dd>
        {account.twoFactor && (
          <>
            <dt>{t('Recovery codes left')}</dt>
            <dd>{account.recoveryLeft}</dd>
          </>
        )}
      </dl>
      {account.twoFactor && account.recoveryLeft < FEW_CODES && (
        <Banner kind="warn">
          {t('You are running out of recovery codes. Make new ones while you can still sign in.')}
        </Banner>
      )}
      <div className={styles.actions}>
        <Button onClick={() => void openChangePassword({ id: server, name })}>
          {t('Change password…')}
        </Button>
        {account.sendsMail && (
          <Button onClick={() => then(setEmail(server, account.email ?? ''))}>
            {t('Set email…')}
          </Button>
        )}
        {account.twoFactor ? (
          <>
            <Button onClick={() => then(newRecoveryCodes(server))}>
              {t('New recovery codes…')}
            </Button>
            <Button onClick={() => then(turnOffTwoFactor(server))}>
              {t('Turn off two-factor sign-in…')}
            </Button>
          </>
        ) : (
          <Button onClick={() => then(turnOnTwoFactor(server))}>
            {t('Turn on two-factor sign-in…')}
          </Button>
        )}
      </div>
    </>
  );
}
