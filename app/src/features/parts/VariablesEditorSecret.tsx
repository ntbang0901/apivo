import { Eye, EyeOff } from 'lucide-react';
import { useState } from 'react';
import type { LocalValue } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { toastError } from '@/ui/toast';
import { ValueBox } from '@/ui/ValueBox';
import { useHeldText } from './heldText';
import { attempt } from './items';
import styles from './VariablesEditor.module.css';

interface Props {
  scope: string;
  name: string;
  saved: LocalValue | undefined;
  index: number;
}

/** A secret value is stored on leaving the field, without saving the file, since it is not in the file. */
export function SecretValue({ scope, name, saved, index }: Props) {
  const [shown, setShown] = useState(false);
  const save = async (typed: string) => {
    if (!name) return;
    try {
      await call('variables.set', { scope, name, value: typed, secret: true });
    } catch (error) {
      toastError(t("Couldn't store the value"), error);
      throw error;
    }
    if (!shown) setText((now) => (now === typed ? null : now));
  };
  const {
    draft: text,
    setDraft: setText,
    type,
    keep,
  } = useHeldText(`secret ${scope} ${name}`, save);
  const has = saved !== undefined && !saved.removed;
  const toggle = () =>
    attempt(t("Couldn't read the value"), async () => {
      if (!shown && text === null && has) {
        setText((await call('variables.reveal', { scope, name })) ?? '');
      }
      if (shown) setText(null);
      setShown(!shown);
    });
  return (
    <div className={styles.secret}>
      <ValueBox
        aria-label={t('Secret value, row {row}', { row: index + 1 })}
        masked={!shown}
        value={text ?? ''}
        placeholder={has ? '••••••••' : t('No value on this machine yet')}
        disabled={!name}
        onValue={type}
        onBlur={keep}
        onEnter={keep}
      />
      <IconButton
        label={shown ? t('Hide value') : t('Show value')}
        icon={shown ? EyeOff : Eye}
        size="sm"
        disabled={!has && text === null}
        // Keeps focus in the input, so pressing this button does not count as finishing typing.
        onPointerDown={(event) => event.preventDefault()}
        onClick={() => void toggle()}
      />
    </div>
  );
}
