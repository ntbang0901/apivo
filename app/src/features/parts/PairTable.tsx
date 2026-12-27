import clsx from 'clsx';
import { ClipboardCopy, Copy, Eye, EyeOff } from 'lucide-react';
import { use, useState } from 'react';
import type { Pair } from '@/engine/api';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { LongText } from '@/ui/LongText';
import { ContextMenu, type MenuEntry } from '@/ui/Menu';
import { HeaderName } from './HeaderName';
import { ShowSecrets } from './Masked';
import styles from './PairTable.module.css';

/** Cookie hay token dài cả nghìn ký tự không được đẩy các dòng khác ra khỏi màn hình. */
const LONG = 400;

interface Props {
  title?: string;
  pairs: Pair[];
  /** Menu chuột phải của một dòng. */
  menu?: ((pair: Pair) => MenuEntry[]) | undefined;
}

/** Header, metadata hay trailer của response, đúng thứ tự trên đường truyền. */
export function PairTable({ title, pairs, menu }: Props) {
  if (!pairs.length) return null;
  const items = (target: Element) => {
    const pair = pairs[Number(target.closest<HTMLElement>('[data-row]')?.dataset.row ?? -1)];
    return pair ? (menu?.(pair) ?? []) : [];
  };
  const rows = (
    <tbody>
      {pairs.map((pair, index) => (
        <Row key={index} index={index} pair={pair} />
      ))}
    </tbody>
  );
  return (
    <section aria-label={title} className={styles.section}>
      {title && <h3 className={styles.title}>{title}</h3>}
      <table className={styles.table}>
        <thead>
          <tr>
            <th>Key</th>
            <th>Value</th>
          </tr>
        </thead>
        {menu ? <ContextMenu items={items}>{rows}</ContextMenu> : rows}
      </table>
    </section>
  );
}

function Row({ pair: { name, value, secret }, index }: { pair: Pair; index: number }) {
  const isMasked = !use(ShowSecrets) && secret;
  const [shown, setShown] = useState(false);
  return (
    <tr data-row={index}>
      <td>
        <div className={styles.cell}>
          <span className={clsx(styles.text, 'selectable')}>
            <HeaderName name={name} />
          </span>
          <span className={styles.tools}>
            <IconButton
              label={t('Chép cả dòng')}
              icon={ClipboardCopy}
              size="sm"
              onClick={() => void copyText(`${name}: ${value}`)}
            />
          </span>
        </div>
      </td>
      <td>
        <div className={styles.cell}>
          <span className={clsx(styles.text, 'selectable')}>
            {isMasked && !shown ? (
              <span className={styles.masked}>••••••••</span>
            ) : (
              <LongText text={value} limit={LONG} />
            )}
          </span>
          {isMasked && (
            <IconButton
              label={shown ? t('Che giá trị') : t('Hiện giá trị')}
              icon={shown ? EyeOff : Eye}
              size="sm"
              onClick={() => setShown(!shown)}
            />
          )}
          {value && (
            <span className={styles.tools}>
              <IconButton
                label={t('Chép giá trị')}
                icon={Copy}
                size="sm"
                onClick={() => void copyText(value)}
              />
            </span>
          )}
        </div>
      </td>
    </tr>
  );
}
