import { useEffect, useState } from 'react';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { Button } from '@/ui/Button';
import { TextField } from '@/ui/TextField';

/** Tên các mật khẩu đã cất. Giá trị thì không bao giờ được đọc ngược ra giao diện. */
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
  /** `proxy`, hoặc ID của một chứng chỉ. */
  name: string;
  label: string;
}

/** Mật khẩu được mã hóa và cất trên máy này ngay khi rời ô. */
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
