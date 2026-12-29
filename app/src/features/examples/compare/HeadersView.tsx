import { type RefObject, useEffect, useRef } from 'react';
import { flash } from '@/editor/place';
import type { HeaderDifference } from '@/engine/api';
import { t } from '@/i18n';
import { EmptyState } from '@/ui/Notice';
import { HeaderName } from '../../parts/HeaderName';
import { Masked } from '../../parts/Masked';
import styles from './compare.module.css';

interface Props {
  titles: [left: string, right: string];
  headers: HeaderDifference[];
  /** The header to point out. A new object on each click, so clicking again still works. */
  wanted: { name: string } | null;
}

/** The headers of both sides, only the differing ones. */
export function HeadersView({ titles: [left, right], headers, wanted }: Props) {
  const table = useRef<HTMLTableElement>(null);
  useFlash(table, wanted);
  if (!headers.length) return <EmptyState title={t('The headers are identical')} />;
  return (
    <div className={styles.headers}>
      <table ref={table}>
        <thead>
          <tr>
            <th scope="col">Header</th>
            <th scope="col">{left}</th>
            <th scope="col">{right}</th>
          </tr>
        </thead>
        <tbody>
          {headers.map((header, index) => (
            <tr
              key={`${header.name} ${index}`}
              data-name={header.name}
              className={header.ignored ? styles.dim : undefined}
            >
              <th scope="row">
                <HeaderName name={header.name} />
                {header.ignored && <span className={styles.note}>{t('not counted')}</span>}
              </th>
              <Value text={header.left} isSecret={header.secret} />
              <Value text={header.right} isSecret={header.secret} />
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Value({ text, isSecret }: { text: string | null; isSecret: boolean }) {
  if (text === null) return <td className={styles.note}>{t('none')}</td>;
  return (
    <td className="selectable">
      <Masked value={text} masked={isSecret ? '••••••••' : null}>
        {(shown) => <span className="mono">{shown}</span>}
      </Masked>
    </td>
  );
}

function useFlash(table: RefObject<HTMLTableElement | null>, wanted: Props['wanted']): void {
  useEffect(() => {
    const rows = table.current?.querySelectorAll<HTMLElement>('[data-name]') ?? [];
    const row = [...rows].find(({ dataset }) => dataset.name === wanted?.name);
    row?.scrollIntoView({ block: 'nearest' });
    if (row) flash(row);
  }, [table, wanted]);
}
