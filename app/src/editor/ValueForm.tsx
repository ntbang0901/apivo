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

/** Đặt giá trị riêng của máy này cho một biến đã khai báo. File chung không đổi. */
export function ValueForm({ variable, editNow, typed, onDone }: Props) {
  const { scope, name, secret } = variable;
  const initial = secret ? '' : shownValue(variable);
  const [text, setText] = useState(initial);
  /** Chữ đang có sẵn trong ô, để biết người dùng đã gõ gì mới chưa. */
  const [before, setBefore] = useState(initial);
  const [seen, setSeen] = useState(!secret);
  const reveal = async () => {
    try {
      const value = await call('variables.reveal', { scope, name });
      setText(value ?? '');
      setBefore(value ?? '');
      setSeen(true);
    } catch (error) {
      toastError(t('Chưa đọc được giá trị'), error);
    }
  };
  const save = async () => {
    try {
      await call('variables.set', { scope, name, value: likeBefore(text, variable.value), secret });
      return true;
    } catch (error) {
      toastError(t('Chưa đặt được giá trị'), error);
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
        aria-label={t('Giá trị trên máy này')}
        className={styles.value}
        masked={!seen}
        value={text}
        placeholder={secret && !seen && !variable.empty ? '••••••' : t('Chưa có giá trị')}
        onChange={(event) => setText(event.target.value)}
        onEnter={() => void submitNow()}
      />
      {!seen && !variable.empty && (
        <IconButton label={t('Hiện giá trị')} icon={Eye} onClick={() => void reveal()} />
      )}
      <Button type="submit" size="sm" disabled={text === before}>
        {t('Đặt')}
      </Button>
    </form>
  );
}

/** Giữ kiểu cũ của giá trị: số vẫn là số, nếu chữ mới còn đọc được thành số. */
export function likeBefore(text: string, old: JsonValue): JsonValue {
  if (typeof old === 'string' || old === null) return text;
  try {
    const parsed = JSON.parse(text) as JsonValue;
    return typeof parsed === typeof old ? parsed : text;
  } catch {
    return text;
  }
}
