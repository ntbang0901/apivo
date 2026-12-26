import { Copy } from 'lucide-react';
import type { JsonValue } from '@/engine/api';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { ValueTree } from '@/ui/ValueTree';
import styles from './OpenedValue.module.css';

/** Hiện trọn một giá trị dài hoặc lồng nhau. */
export async function showValue(title: string, text: string): Promise<void> {
  await openDialog((close) => (
    <Dialog
      title={title}
      size="lg"
      onClose={() => close()}
      extra={
        <Button icon={Copy} onClick={() => void copyText(text)}>
          {t('Chép')}
        </Button>
      }
    >
      <OpenedValue text={text} />
    </Dialog>
  ));
}

/** Dài hơn thế thì đọc thành cây chỉ làm giao diện khựng. */
const MOST_TREE = 2 * 1024 * 1024;
const MOST_TEXT = 200_000;

/** Object và danh sách hiện thành cây, thứ khác hiện nguyên chữ. */
export function OpenedValue({ text }: { text: string }) {
  const value = structureOf(text);
  if (value !== null) {
    return (
      <div className={styles.value}>
        <ValueTree value={value} open />
      </div>
    );
  }
  return (
    <pre className={styles.value}>
      {text.slice(0, MOST_TEXT) || <span className={styles.empty}>{t('Trống')}</span>}
      {text.length > MOST_TEXT && '…'}
    </pre>
  );
}

function structureOf(text: string): JsonValue {
  if (!/^\s*[{[]/.test(text) || text.length > MOST_TREE) return null;
  // Số lớn sẽ bị làm tròn khi đọc bằng JavaScript, nên để nguyên chữ.
  if (/[\d.]{16,}/.test(text)) return null;
  try {
    return JSON.parse(text) as JsonValue;
  } catch {
    return null;
  }
}
