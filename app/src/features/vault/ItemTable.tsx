import { useVirtualizer } from '@tanstack/react-virtual';
import { ArrowDown, ArrowUp } from 'lucide-react';
import { useMemo, useRef } from 'react';
import type { VaultItemView, VaultUse } from '@/engine/api';
import { t } from '@/i18n';
import { Checkbox } from '@/ui/Toggle';
import { ItemRow } from './ItemRow';
import styles from './ItemTable.module.css';
import { nextOrder, type Order, usesByName } from './rows';

const ROW = 44;
/** Ít hơn chừng này thì vẽ hết, để tìm trong trang và trình đọc màn hình thấy đủ. */
const MANY = 200;
const COLUMNS = 8;

interface Props {
  items: VaultItemView[];
  uses: VaultUse[];
  order: Order;
  onOrder: (order: Order) => void;
  picked: ReadonlySet<string>;
  onPick: (picked: ReadonlySet<string>) => void;
}

export function ItemTable({ items, uses, order, onOrder, picked, onPick }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const places = useMemo(() => usesByName(uses), [uses]);
  const isMany = items.length > MANY;
  const list = useVirtualizer({
    count: isMany ? items.length : 0,
    getScrollElement: () => box.current,
    estimateSize: () => ROW,
    overscan: 12,
  });
  const rows = list.getVirtualItems();
  const first = isMany ? (rows[0]?.index ?? 0) : 0;
  const end = isMany ? (rows.at(-1)?.index ?? -1) + 1 : items.length;
  const chosen = items.filter(({ id }) => picked.has(id)).length;
  const toggle = (id: string, on: boolean) => {
    const next = new Set(picked);
    if (on) next.add(id);
    else next.delete(id);
    onPick(next);
  };
  const heading = (by: Order['by'], label: string) => {
    const Arrow = order.down ? ArrowDown : ArrowUp;
    const isCurrent = order.by === by;
    return (
      <th
        scope="col"
        className={styles[by]}
        aria-sort={isCurrent ? (order.down ? 'descending' : 'ascending') : 'none'}
      >
        <button type="button" className={styles.sort} onClick={() => onOrder(nextOrder(order, by))}>
          {label}
          {isCurrent && <Arrow size={12} aria-hidden />}
        </button>
      </th>
    );
  };
  return (
    <div ref={box} className={styles.scroll}>
      <table
        className={styles.table}
        aria-label={t('Các mục trong két')}
        aria-rowcount={items.length}
      >
        <thead>
          <tr>
            <th scope="col" className={styles.pick}>
              <Checkbox
                hideLabel
                label={t('Chọn tất cả')}
                checked={chosen > 0 && chosen === items.length}
                indeterminate={chosen > 0 && chosen < items.length}
                onChange={(on) => onPick(new Set(on ? items.map(({ id }) => id) : []))}
              />
            </th>
            {heading('name', t('Tên'))}
            <th scope="col" className={styles.secret}>
              {t('Giá trị')}
            </th>
            <th scope="col" className={styles.domains}>
              {t('Chỉ gửi tới')}
            </th>
            <th scope="col" className={styles.used}>
              {t('Dùng ở')}
            </th>
            {heading('usedAt', t('Dùng lần cuối'))}
            <th scope="col" className={styles.on}>
              {t('Bật')}
            </th>
            <th scope="col" className={styles.buttons}>
              <span className="sr-only">{t('Thao tác')}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          <Gap height={first * ROW} />
          {items.slice(first, end).map((item) => (
            <ItemRow
              key={item.id}
              item={item}
              uses={places.get(item.name) ?? []}
              picked={picked.has(item.id)}
              onPick={(on) => toggle(item.id, on)}
            />
          ))}
          <Gap height={(items.length - end) * ROW} />
        </tbody>
      </table>
    </div>
  );
}

/** Chỗ của những dòng chưa vẽ. */
function Gap({ height }: { height: number }) {
  if (height <= 0) return null;
  return (
    <tr aria-hidden className={styles.gap}>
      <td colSpan={COLUMNS} style={{ height }} />
    </tr>
  );
}
