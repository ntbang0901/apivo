import { Copy, Eye, EyeOff } from 'lucide-react';
import { useState } from 'react';
import type { TokenView, TokenValues as Values } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { LongText } from '@/ui/LongText';
import styles from './TokensTab.module.css';

const LONG = 300;

/** The real value is only requested from the store when the user presses show or copy. */
export function TokenValues({ token }: { token: TokenView }) {
  const [shown, setShown] = useState<Partial<Values>>({});
  const rows: { field: keyof Values; name: string }[] = [
    { field: 'access', name: 'Access token' },
    ...(token.hasIdToken ? [{ field: 'idToken' as const, name: 'ID token' }] : []),
    ...(token.hasRefreshToken ? [{ field: 'refresh' as const, name: 'Refresh token' }] : []),
  ];
  const read = () =>
    attempt(t("Couldn't read the token"), () => call('token.reveal', { id: token.id }));
  const toggle = async (field: keyof Values) => {
    if (shown[field] !== undefined) {
      const { [field]: _, ...others } = shown;
      return setShown(others);
    }
    const values = await read();
    if (values) setShown((now) => ({ ...now, [field]: values[field] }));
  };
  const copy = async (field: keyof Values) => {
    const value = (await read())?.[field];
    if (value) await copyText(value, t('Token copied'));
  };
  return (
    <div className={styles.values}>
      {rows.map(({ field, name }) => {
        const value = shown[field];
        return (
          <div key={field} className={styles.value}>
            <span className={styles.claim}>{name}</span>
            <span className={styles.secret}>
              {value == null ? '••••••••' : <LongText text={value} limit={LONG} />}
            </span>
            <IconButton
              label={value == null ? t('Show {name}', { name }) : t('Hide {name}', { name })}
              icon={value == null ? Eye : EyeOff}
              size="sm"
              onClick={() => void toggle(field)}
            />
            <IconButton
              label={t('Copy {name}', { name })}
              icon={Copy}
              size="sm"
              onClick={() => void copy(field)}
            />
          </div>
        );
      })}
    </div>
  );
}
