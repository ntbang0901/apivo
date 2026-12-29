import { KeyRound, Trash2 } from 'lucide-react';
import type { Compose } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Life } from './Life';
import { useTokenStatus } from './status';
import styles from './TokenCard.module.css';
import { titleOf } from './words';

/** The token taken from the sign-in request. Removing it makes the app sign in again on the next send. */
export function LoginRequestToken({ request }: { request: Compose }) {
  const { status, problem } = useTokenStatus(request);
  const token = status?.tokens.find(({ active }) => active);
  const why = problem ?? status?.problem;
  return (
    <section aria-label={t('Token')} className={styles.card}>
      <div className={styles.line}>
        <KeyRound size={16} aria-hidden className={styles.icon} />
        {token ? (
          <>
            <span className={styles.name}>{titleOf(token)}</span>
            <Life expiresAt={token.expiresAt} />
            <div className={styles.actions}>
              <Button
                size="sm"
                icon={Trash2}
                onClick={() =>
                  void attempt(t("Couldn't drop the token"), () =>
                    call('token.remove', { ids: [token.id] }),
                  )
                }
              >
                {t('Drop token and sign in again')}
              </Button>
            </div>
          </>
        ) : (
          <span className={styles.none}>
            {why ? sentence(why) : t('No token yet. The app signs in on the first send.')}
          </span>
        )}
      </div>
    </section>
  );
}
