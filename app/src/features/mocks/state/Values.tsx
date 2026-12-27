import { useVirtualizer } from '@tanstack/react-virtual';
import { Pencil, Trash2 } from 'lucide-react';
import { useMemo, useRef, useState } from 'react';
import type { JsonValue } from '@/engine/api';
import { t } from '@/i18n';
import { fold } from '@/search/match';
import { IconButton } from '@/ui/Button';
import { SearchField } from '@/ui/TextField';
import { ValueTree } from '@/ui/ValueTree';
import styles from './State.module.css';

const ROW = 33;
/** Ít hơn chừng này khóa thì nhìn là thấy, không cần ô tìm. */
const MANY = 12;

const byKey = new Intl.Collator('vi', { numeric: true });

interface Props {
  values: Record<string, JsonValue>;
  /** Vắng mặt là chỉ xem. */
  onEdit?: (key: string, value: JsonValue) => Promise<void>;
  onRemove?: (key: string, value: JsonValue) => Promise<void>;
}

/** Code có thể ghi hàng nghìn khóa, nên chỉ vẽ những dòng gần chỗ đang xem. */
export function Values({ values, onEdit, onRemove }: Props) {
  const [query, setQuery] = useState('');
  const box = useRef<HTMLDivElement>(null);
  const keys = useMemo(() => Object.keys(values).sort(byKey.compare), [values]);
  const words = fold(query.trim());
  const shown = words ? keys.filter((key) => fold(key).includes(words)) : keys;
  const list = useVirtualizer({
    count: shown.length,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    getItemKey: (index) => shown[index] ?? index,
    overscan: 10,
    measureElement: (row) => row.getBoundingClientRect().height || ROW,
  });
  const rows = list.getVirtualItems();
  const before = rows[0]?.start ?? 0;
  const after = list.getTotalSize() - (rows.at(-1)?.end ?? 0);
  return (
    <>
      {keys.length > MANY && (
        <SearchField
          label={t('Tìm theo khóa')}
          value={query}
          onChange={setQuery}
          className={styles.search}
        />
      )}
      {!shown.length && <p className={styles.none}>{t('Không có khóa nào khớp')}</p>}
      <div ref={box} className={styles.scroller}>
        <table
          className={styles.table}
          aria-label={t('State của mock')}
          aria-rowcount={shown.length}
        >
          <tbody>
            <Space height={before} />
            {rows.map(({ index, key }) => {
              const name = shown[index] ?? '';
              const value = values[name] ?? null;
              return (
                <tr
                  key={key}
                  ref={list.measureElement}
                  data-index={index}
                  aria-rowindex={index + 1}
                >
                  <th scope="row" className="mono selectable" title={name}>
                    {name}
                  </th>
                  <td className="mono selectable">
                    <ValueTree value={value} />
                  </td>
                  <td className={styles.actions}>
                    {onEdit && (
                      <IconButton
                        label={t('Sửa {key}', { key: name })}
                        icon={Pencil}
                        size="sm"
                        onClick={() => void onEdit(name, value)}
                      />
                    )}
                    {onRemove && (
                      <IconButton
                        label={t('Xóa khóa {key}', { key: name })}
                        icon={Trash2}
                        size="sm"
                        onClick={() => void onRemove(name, value)}
                      />
                    )}
                  </td>
                </tr>
              );
            })}
            <Space height={after} />
          </tbody>
        </table>
      </div>
    </>
  );
}

/** Chỗ của những dòng chưa vẽ. */
const Space = ({ height }: { height: number }) =>
  height > 0 && (
    <tr aria-hidden className={styles.space}>
      <td colSpan={3} style={{ height }} />
    </tr>
  );
