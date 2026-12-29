import { Eye } from 'lucide-react';
import { type FormEvent, type Ref, useImperativeHandle, useState } from 'react';
import type { JsonValue, VisibleVariable } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { toastError } from '@/ui/toast';
import { ValueBox } from '@/ui/ValueBox';
import { shownValue } from './template';
import type { Keep } from './VariableCard';
import styles from './VariableCard.module.css';

interface Props {
  variable: VisibleVariable;
  editNow: boolean;
  typed: Ref<Keep>;
  onDone: () => void;
}

/** Sets this machine's own value for a declared variable. The shared file does not change. */
export function ValueForm({ variable, editNow, typed, onDone }: Props) {
  const { scope, name, secret } = variable;
  const initial = secret ? '' : shownValue(variable);
  const [text, setText] = useState(initial);
  /** The text already in the field, to know whether the user has typed anything new. */
  const [before, setBefore] = useState(initial);
  const [seen, setSeen] = useState(!secret);
  const reveal = async () => {
    try {
      const value = await call('variables.reveal', { scope, name });
      setText(value ?? '');
      setBefore(value ?? '');
      setSeen(true);
    } catch (error) {
      toastError(t("Couldn't read the value"), error);
    }
  };
  const save = async () => {
    try {
      await call('variables.set', { scope, name, value: likeBefore(text, variable.value), secret });
      return true;
    } catch (error) {
      toastError(t("Couldn't set the value"), error);
      return false;
    }
  };
  useImperativeHandle<Keep, Keep>(typed, () => (text === before ? null : () => void save()));
  const submitNow = async () => {
    if (text !== before && (await save())) onDone();
  };
  const submit = (event: FormEvent) => {
    event.preventDefault();
    event.stopPropagation();
    void submitNow();
  };
  return (
    <form className={styles.form} onSubmit={submit}>
      <ValueBox
        data-first-focus={editNow || undefined}
        aria-label={t('Value on this machine')}
        className={styles.value}
        masked={!seen}
        value={text}
        placeholder={secret && !seen && !variable.empty ? '••••••' : t('No value yet')}
        onValue={setText}
        onEnter={() => void submitNow()}
      />
      {!seen && !variable.empty && (
        <IconButton label={t('Show value')} icon={Eye} onClick={() => void reveal()} />
      )}
      <Button type="submit" size="sm" disabled={text === before}>
        {t('Set')}
      </Button>
    </form>
  );
}

/** Keeps the old type of the value: a number stays a number if the new text still reads as one. */
export function likeBefore(text: string, old: JsonValue): JsonValue {
  if (typeof old === 'string' || old === null) return text;
  try {
    const parsed = JSON.parse(text) as JsonValue;
    return typeof parsed === typeof old ? parsed : text;
  } catch {
    return text;
  }
}
