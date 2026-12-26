import { Copy } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import type { JsonValue } from '@/engine/api';
import { call } from '@/engine/client';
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
  const value = useMemo(() => structureOf(text), [text]);
  if (value === null) return <Plain text={text} />;
  // Số dài sẽ bị làm tròn khi đọc bằng JavaScript, nên chỉ để phần ruột xuống dòng và thụt vào.
  if (hasLongNumber(text)) return <Laid text={text} />;
  return (
    <div className={styles.value}>
      <ValueTree value={value} open />
    </div>
  );
}

function Plain({ text }: { text: string }) {
  return (
    <pre className={styles.value}>
      {text.slice(0, MOST_TEXT) || <span className={styles.empty}>{t('Trống')}</span>}
      {text.length > MOST_TEXT && '…'}
    </pre>
  );
}

function Laid({ text }: { text: string }) {
  const [laid, setLaid] = useState(text);
  useEffect(() => {
    let stale = false;
    call('text.format', { text, kind: 'json', indent: '  ' }).then(
      (made) => !stale && setLaid(made),
      () => !stale && setLaid(text),
    );
    return () => {
      stale = true;
    };
  }, [text]);
  return <Plain text={laid} />;
}

/** Số trong chuỗi, như mã đơn hàng hay mốc thời gian, thì không bị làm tròn. */
export const hasLongNumber = (text: string): boolean =>
  /[\d.]{16,}/.test(text.replace(/"(?:[^"\\]|\\.)*"/g, '""'));

function structureOf(text: string): JsonValue {
  if (!/^\s*[{[]/.test(text) || text.length > MOST_TREE) return null;
  try {
    return JSON.parse(text) as JsonValue;
  } catch {
    return null;
  }
}
