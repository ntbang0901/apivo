import { useEffect, useState } from 'react';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { Button } from '@/ui/Button';
import { TextField } from '@/ui/TextField';

/** Names of stored passwords. Values are never read back into the interface. */
function useSavedSecrets(): string[] {
  const [names, setNames] = useState<string[]>([]);
  useEffect(() => {
    let stale = false;
    const load = () =>
      call('settings.secrets')
        .then((list) => !stale && setNames(list))
        .catch(() => {});
    void load();
    const stop = onEngine('settingsChanged', load);
    return () => {
      stale = true;
      stop();
    };
  }, []);
  return names;
}

interface Props {
  /** `proxy`, or a certificate ID. */
  name: string;
  label: string;
}

/** The password is encrypted and stored on this machine as soon as you leave the field. */
export function SecretSetting({ name, label }: Props) {
  const has = useSavedSecrets().includes(name);
  const [text, setText] = useState('');
  const set = (value: string | null) =>
    attempt(t("Couldn't store the password"), async () => {
      await call('settings.setSecret', { name, value });
      setText('');
    });
  return (
    <TextField
      type="password"
      label={label}
      value={text}
      placeholder={has ? t('Set, type to replace it') : ''}
      onChange={setText}
      onBlur={() => text && void set(text)}
      action={has && <Button onClick={() => void set(null)}>{t('Delete')}</Button>}
    />
  );
}
