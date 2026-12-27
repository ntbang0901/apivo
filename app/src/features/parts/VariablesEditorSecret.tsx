import { Eye, EyeOff } from 'lucide-react';
import { useState } from 'react';
import type { LocalValue } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { useHeldText } from './heldText';
import { attempt } from './items';
import styles from './VariablesEditor.module.css';

interface Props {
  scope: string;
  name: string;
  saved: LocalValue | undefined;
  index: number;
}

/** Giá trị bí mật được cất ngay khi rời ô, không chờ lưu file vì nó không nằm trong file. */
export function SecretValue({ scope, name, saved, index }: Props) {
  const [shown, setShown] = useState(false);
  const save = async (typed: string) => {
    if (!name) return;
    await attempt(t('Chưa cất được giá trị'), async () => {
      await call('variables.set', { scope, name, value: typed, secret: true });
      if (!shown) setText((now) => (now === typed ? null : now));
    });
  };
  const {
    draft: text,
    setDraft: setText,
    type,
    keep,
  } = useHeldText(`secret ${scope} ${name}`, save);
  const has = saved !== undefined && !saved.removed;
  const toggle = () =>
    attempt(t('Chưa đọc được giá trị'), async () => {
      if (!shown && text === null && has) {
        setText((await call('variables.reveal', { scope, name })) ?? '');
      }
      if (shown) setText(null);
      setShown(!shown);
    });
  return (
    <div className={styles.secret}>
      <input
        aria-label={t('Giá trị bí mật, dòng {row}', { row: index + 1 })}
        type={shown ? 'text' : 'password'}
        value={text ?? ''}
        placeholder={has ? '••••••••' : t('Chưa có giá trị trên máy này')}
        autoComplete="off"
        spellCheck={false}
        disabled={!name}
        onChange={(event) => type(event.target.value)}
        onBlur={keep}
        onKeyDown={(event) => {
          if (event.key === 'Enter' && !event.nativeEvent.isComposing) keep();
        }}
      />
      <IconButton
        label={shown ? t('Ẩn giá trị') : t('Hiện giá trị')}
        icon={shown ? EyeOff : Eye}
        size="sm"
        disabled={!has && text === null}
        // Giữ focus ở ô nhập, để bấm nút này không bị coi là đã gõ xong.
        onPointerDown={(event) => event.preventDefault()}
        onClick={() => void toggle()}
      />
    </div>
  );
}
