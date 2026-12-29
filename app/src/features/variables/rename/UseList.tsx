import { useMemo } from 'react';
import type { UsedItem, VariableUse } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { useTree } from '@/state/tree';
import { ItemName, namedOr } from '@/ui/ItemName';
import { describePlace } from '../../parts/openHit';
import { titleOf } from '../../parts/titles';
import styles from './UseList.module.css';

/** Nobody reads more than this, and the dialog opens much slower. */
const MOST = 300;

interface Props {
  items: UsedItem[];
  name: string;
  /** When present each place shows both old and new name. */
  to?: string | undefined;
  onOpen?: ((item: UsedItem, use: VariableUse) => void) | undefined;
}

export function UseList({ items, name, to, onOpen }: Props) {
  const shown = useMemo(() => firstUses(items), [items]);
  const total = items.reduce((sum, { uses }) => sum + uses.length, 0);
  const hidden = total - shown.reduce((sum, { uses }) => sum + uses.length, 0);
  return (
    <div className={styles.list}>
      {shown.map((item) => (
        <section key={item.id} aria-label={titleOf(item)}>
          <Head item={item} />
          <ul>
            {item.uses.map((use) => (
              <li key={`${use.pointer} ${use.from} ${use.line}`}>
                {onOpen ? (
                  <button type="button" className={styles.use} onClick={() => onOpen(item, use)}>
                    <Use use={use} name={name} to={to} />
                  </button>
                ) : (
                  <div className={styles.use}>
                    <Use use={use} name={name} to={to} />
                  </div>
                )}
              </li>
            ))}
          </ul>
        </section>
      ))}
      {hidden > 0 && (
        <p className={styles.more}>
          {t('and {count} more {count:use|uses}', { count: formatNumber(hidden) })}
        </p>
      )}
    </div>
  );
}

function firstUses(items: UsedItem[]): UsedItem[] {
  let left = MOST;
  return items.flatMap((item) => {
    const uses = item.uses.slice(0, left);
    left -= uses.length;
    return uses.length ? [{ ...item, uses }] : [];
  });
}

function Head({ item }: { item: UsedItem }) {
  const { id, kind, method, path, unsaved } = item;
  const color = useTree(({ nodes }) => nodes[id]?.color ?? null);
  const name = titleOf(item);
  return (
    <header className={styles.head}>
      <ItemIcon node={{ id, kind, method, color }} />
      <span className={styles.name} title={[...path, name].map(namedOr).join(' › ')}>
        <ItemName name={name} />
        <span className={styles.path}>{path.map(namedOr).join(' › ')}</span>
      </span>
      {unsaved && <span className={styles.unsaved}>{t('unsaved')}</span>}
    </header>
  );
}

/** Keeps only a few characters before, so the variable name is not pushed out of view. */
const LEAD = 26;

function nearEnd(text: string): string {
  const letters = [...text];
  return letters.length > LEAD ? `…${letters.slice(-LEAD).join('')}` : text;
}

interface UseProps {
  use: VariableUse;
  name: string;
  to: string | undefined;
}

function Use({ use, name, to }: UseProps) {
  return (
    <>
      <span className={styles.where}>{describePlace(use)}</span>
      <code className={styles.excerpt}>
        <span>{nearEnd(use.before)}</span>
        {to ? (
          <>
            <del>{name}</del>
            <ins>{to}</ins>
          </>
        ) : (
          <mark>{name}</mark>
        )}
        <span className={styles.after}>{use.after}</span>
      </code>
    </>
  );
}
