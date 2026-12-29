import { useState } from 'react';
import type { JsonValue } from '@/engine/api';
import { MASK } from '@/features/parts/raw';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import styles from './State.module.css';

/** The new value wrapped in an object, so `null` differs from cancel. */
export const editValue = (key: string, old: JsonValue): Promise<{ value: JsonValue } | undefined> =>
  openDialog<{ value: JsonValue }>((close) => <EditValue name={key} old={old} close={close} />);

/** Places the app knows are secret show only a mask, so the real value is not here. */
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
      title={t('Edit {key}', { key: name })}
      size="md"
      onClose={() => close()}
      onSubmit={() => !isBroken && close(parsed)}
      submitLabel={t('Save')}
      submitDisabled={isBroken}
    >
      <textarea
        data-first-focus
        className={`${styles.area} mono`}
        aria-label={t('JSON value')}
        aria-invalid={isBroken}
        rows={14}
        // No wrapping: a value tens of thousands of lines long takes many seconds to open with wrapping.
        wrap="off"
        spellCheck={false}
        value={text}
        onChange={(event) => setText(event.target.value)}
      />
      {isMasked(old) && (
        <p className={styles.note}>
          {t('Parts shown as {mask} are hidden secrets. To save, type the real value there.', {
            mask: MASK,
          })}
        </p>
      )}
      {isBroken && <p className={styles.broken}>{t('Invalid JSON: {why}', { why: parsed })}</p>}
    </Dialog>
  );
}
