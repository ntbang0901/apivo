import { formatDate, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import styles from './TextDialog.module.css';
import type { Jwt } from './transform';

interface Props {
  title: string;
  text: string;
  onClose: () => void;
}

/** The result of converting a stretch of text where it cannot be edited, for copying. */
export function TextDialog({ title, text, onClose }: Props) {
  return (
    <Dialog
      title={title}
      onClose={onClose}
      extra={
        <Button data-first-focus onClick={() => void copyText(text)}>
          {t('Copy')}
        </Button>
      }
    >
      <pre className={styles.text}>{text}</pre>
    </Dialog>
  );
}

/** Beyond this JavaScript cannot write the date. */
const FURTHEST = 8.64e15;
const WHEN: Intl.DateTimeFormatOptions = { dateStyle: 'medium', timeStyle: 'medium' };
const TIMES: Record<string, () => string> = {
  iat: () => t('Issued at'),
  nbf: () => t('Valid from'),
  exp: () => t('Expires'),
};

export function JwtDialog({
  jwt: { header, payload },
  onClose,
}: {
  jwt: Jwt;
  onClose: () => void;
}) {
  const { exp } = payload;
  const isExpired = typeof exp === 'number' && exp * 1000 < Date.now();
  return (
    <Dialog
      title={t('JWT contents')}
      size="md"
      onClose={onClose}
      description={t('The app only reads it. The signature is not checked.')}
      extra={
        <Button data-first-focus onClick={() => void copyText(JSON.stringify(payload, null, 2))}>
          {t('Copy payload')}
        </Button>
      }
    >
      <div className={styles.jwt}>
        {Object.entries(TIMES).map(([key, name]) => {
          const at = payload[key];
          return (
            typeof at === 'number' &&
            Math.abs(at * 1000) <= FURTHEST && (
              <div key={key} className={styles.time}>
                <span>{name()}</span>
                <span className="selectable">{formatDate(at * 1000, WHEN)}</span>
                {key === 'exp' && isExpired && (
                  <strong className={styles.expired}>{t('Expired')}</strong>
                )}
              </div>
            )
          );
        })}
        <h3>{t('Header')}</h3>
        <pre className={styles.text}>{JSON.stringify(header, null, 2)}</pre>
        <h3>{t('Content')}</h3>
        <pre className={styles.text}>{JSON.stringify(payload, null, 2)}</pre>
      </div>
    </Dialog>
  );
}
