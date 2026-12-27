import { useState } from 'react';
import type { JsonValue } from '@/engine/api';
import { MASK } from '@/features/parts/raw';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import styles from './State.module.css';

/** Giá trị mới bọc trong object, để `null` khác với hủy. */
export const editValue = (key: string, old: JsonValue): Promise<{ value: JsonValue } | undefined> =>
  openDialog<{ value: JsonValue }>((close) => <EditValue name={key} old={old} close={close} />);

/** Chỗ app biết là bí mật chỉ hiện dấu che, nên giá trị thật không có ở đây. */
export const isMasked = (value: JsonValue): boolean => JSON.stringify(value).includes(MASK);

function read(text: string): { value: JsonValue } | string {
  try {
    return { value: JSON.parse(text) as JsonValue };
  } catch (error) {
    return error instanceof Error ? error.message : String(error);
  }
}

function EditValue({
  name,
  old,
  close,
}: {
  name: string;
  old: JsonValue;
  close: (next?: { value: JsonValue }) => void;
}) {
  const [text, setText] = useState(() => JSON.stringify(old, null, 2));
  const parsed = read(text);
  const isBroken = typeof parsed === 'string';
  return (
    <Dialog
      title={t('Sửa {key}', { key: name })}
      size="md"
      onClose={() => close()}
      onSubmit={() => !isBroken && close(parsed)}
      submitLabel={t('Lưu')}
      submitDisabled={isBroken}
    >
      <textarea
        data-first-focus
        className={`${styles.area} mono`}
        aria-label={t('Giá trị JSON')}
        aria-invalid={isBroken}
        rows={14}
        // Không ngắt dòng: giá trị dài vài chục nghìn dòng mà ngắt dòng thì mở mất nhiều giây.
        wrap="off"
        spellCheck={false}
        value={text}
        onChange={(event) => setText(event.target.value)}
      />
      {isMasked(old) && (
        <p className={styles.note}>
          {t('Chỗ hiện {mask} là bí mật đang được che. Muốn sửa thì gõ giá trị thật vào chỗ đó.', {
            mask: MASK,
          })}
        </p>
      )}
      {isBroken && <p className={styles.broken}>{t('JSON chưa đúng: {why}', { why: parsed })}</p>}
    </Dialog>
  );
}
