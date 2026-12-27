import { useState } from 'react';
import type { JsonValue } from '@/engine/api';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import styles from './State.module.css';

/** Giá trị mới bọc trong object, để `null` khác với hủy. */
export const editValue = (key: string, old: JsonValue): Promise<{ value: JsonValue } | undefined> =>
  openDialog<{ value: JsonValue }>((close) => <EditValue name={key} old={old} close={close} />);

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
        spellCheck={false}
        value={text}
        onChange={(event) => setText(event.target.value)}
      />
      {isBroken && <p className={styles.broken}>{t('JSON chưa đúng: {why}', { why: parsed })}</p>}
    </Dialog>
  );
}
