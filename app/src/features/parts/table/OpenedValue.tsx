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

/** Shows a long or nested value in full. */
export async function showValue(title: string, text: string): Promise<void> {
  await openDialog((close) => (
    <Dialog
      title={title}
      size="lg"
      onClose={() => close()}
      extra={
        <Button icon={Copy} onClick={() => void copyText(text)}>
          {t('Copy')}
        </Button>
      }
    >
      <OpenedValue text={text} />
    </Dialog>
  ));
}

/** Longer than this, reading it as a tree only stalls the interface. */
const MOST_TREE = 2 * 1024 * 1024;
const MOST_TEXT = 200_000;

/** Objects and lists show as a tree, everything else as text. */
export function OpenedValue({ text }: { text: string }) {
  const value = useMemo(() => structureOf(text), [text]);
  if (value === null) return <Plain text={text} />;
  // Long numbers get rounded when read by JavaScript, so only the engine reflows and indents them.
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
      {text.slice(0, MOST_TEXT) || <span className={styles.empty}>{t('Empty')}</span>}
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

/** Numbers inside strings, like order codes or timestamps, are not rounded. */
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
