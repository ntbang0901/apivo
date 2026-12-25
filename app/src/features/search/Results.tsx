import { useVirtualizer } from '@tanstack/react-virtual';
import clsx from 'clsx';
import { ChevronRight } from 'lucide-react';
import { type KeyboardEvent, useEffect, useRef } from 'react';
import type { SearchHit, SearchItem } from '@/engine/api';
import { formatNumber, t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { useTree } from '@/state/tree';
import { Checkbox } from '@/ui/Toggle';
import { describe, openRow } from './open';
import styles from './Results.module.css';
import { choiceOf, type Row, toggled } from './rows';
import { useSearch } from './state';

const HEIGHTS = { item: 28, hit: 44, more: 28 };

interface Props {
  rows: Row[];
  cursor: string | null;
  onCursor: (key: string) => void;
  onKeyDown: (event: KeyboardEvent) => void;
}

const fold = ({ id }: SearchItem, closed: boolean) =>
  useSearch.setState(({ folded: { [id]: _, ...rest } }) => ({
    folded: closed ? { ...rest, [id]: true } : rest,
  }));

const choose = (row: Row, chosen: boolean) =>
  useSearch.setState(({ skipped }) => ({ skipped: toggled(skipped, row, chosen) }));

export function Results({ rows, cursor, onCursor, onKeyDown }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const { folded, skipped, next } = useSearch();
  const list = useVirtualizer({
    count: rows.length,
    getScrollElement: () => box.current,
    estimateSize: (index) => HEIGHTS[rows[index]?.type ?? 'hit'],
    overscan: 10,
    getItemKey: (index) => rows[index]?.key ?? index,
  });
  const at = rows.findIndex(({ key }) => key === cursor);
  useEffect(() => {
    if (at >= 0) list.scrollToIndex(at);
  }, [at, list]);

  const press = (event: KeyboardEvent) => {
    if (event.target !== event.currentTarget) return;
    const row = rows[at];
    if (row && event.key === ' ' && next !== null) {
      event.preventDefault();
      const isChosen =
        row.type === 'hit' ? isOn(row, skipped) : choiceOf(row.item, skipped) !== 'none';
      choose(row, !isChosen);
    } else if (row && (event.key === 'ArrowLeft' || event.key === 'ArrowRight')) {
      event.preventDefault();
      fold(row.item, event.key === 'ArrowLeft');
      onCursor(row.item.id);
    } else onKeyDown(event);
  };

  return (
    <div
      ref={box}
      id="search-results"
      role="tree"
      tabIndex={0}
      aria-label={t('Kết quả')}
      aria-activedescendant={at >= 0 ? `found-${at}` : undefined}
      className={styles.list}
      onKeyDown={press}
    >
      <div className={styles.space} style={{ height: list.getTotalSize() }}>
        {list.getVirtualItems().map(({ index, key, start, size }) => {
          const row = rows[index];
          if (!row) return null;
          return (
            // biome-ignore lint/a11y/useKeyWithClickEvents: phím do danh sách và ô tìm nhận
            <div
              key={key}
              id={`found-${index}`}
              role="treeitem"
              tabIndex={-1}
              aria-level={row.type === 'item' ? 1 : 2}
              aria-selected={row.key === cursor}
              aria-expanded={row.type === 'item' ? !folded[row.item.id] : undefined}
              className={clsx(styles.row, styles[row.type])}
              style={{ transform: `translateY(${start}px)`, height: size }}
              onClick={() => {
                onCursor(row.key);
                if (row.type === 'item') fold(row.item, !folded[row.item.id]);
                else if (row.type === 'hit') void openRow(row, true);
              }}
            >
              {row.type === 'item' && (
                <Item row={row} closed={Boolean(folded[row.item.id])} skipped={skipped} />
              )}
              {row.type === 'hit' && <Hit row={row} skipped={skipped} />}
              {row.type === 'more' && (
                <span>{t('và {count} chỗ khác', { count: formatNumber(row.count) })}</span>
              )}
            </div>
          );
        })}
      </div>
    </div>
  );
}

const isOn = ({ item, key }: Row, skipped: Record<string, true>) =>
  !skipped[item.id] && !skipped[key];

/** Bấm vào ô chọn thì không mở kết quả. */
function Choice(props: {
  label: string;
  checked: boolean;
  some?: boolean;
  disabled?: boolean;
  onChange: (checked: boolean) => void;
}) {
  const { label, checked, some = false, disabled = false, onChange } = props;
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: chỉ chặn sự kiện của ô chọn bên trong
    // biome-ignore lint/a11y/useKeyWithClickEvents: ô chọn tự nhận phím
    <span className={styles.choice} onClick={(event) => event.stopPropagation()}>
      <Checkbox
        hideLabel
        label={label}
        checked={checked}
        indeterminate={some}
        disabled={disabled}
        onChange={onChange}
      />
    </span>
  );
}

interface ItemProps {
  row: Extract<Row, { type: 'item' }>;
  closed: boolean;
  skipped: Record<string, true>;
}

function Item({ row, closed, skipped }: ItemProps) {
  const { item } = row;
  const { id, kind, name, path, method, unsaved, total } = item;
  const color = useTree(({ nodes }) => nodes[id]?.color ?? null);
  const replacing = useSearch((state) => state.next !== null);
  const choice = choiceOf(item, skipped);
  const shownName = name || t('Chưa đặt tên');
  return (
    <>
      <ChevronRight
        size={14}
        aria-hidden
        className={clsx(styles.chevron, !closed && styles.open)}
      />
      {replacing && (
        <Choice
          label={t('Thay trong {name}', { name: shownName })}
          checked={choice === 'all'}
          some={choice === 'some'}
          disabled={item.hits.every(({ secret }) => secret)}
          onChange={() => choose(row, choice === 'none')}
        />
      )}
      <ItemIcon node={{ id, kind, method, color }} />
      <span className={styles.name} title={[...path, shownName].join(' › ')}>
        {shownName}
        <span className={styles.path}>{path.join(' › ')}</span>
      </span>
      {unsaved && <span className={styles.unsaved}>{t('chưa lưu')}</span>}
      <span className={styles.count}>{formatNumber(total)}</span>
    </>
  );
}

function Hit({
  row,
  skipped,
}: {
  row: Extract<Row, { type: 'hit' }>;
  skipped: Record<string, true>;
}) {
  const { hit } = row;
  const replacing = useSearch((state) => state.next !== null);
  const where = describe(hit).join(' · ');
  return (
    <>
      {replacing && (
        <Choice
          label={t('Thay ở {place}', { place: where })}
          checked={!hit.secret && isOn(row, skipped)}
          disabled={hit.secret}
          onChange={(next) => choose(row, next)}
        />
      )}
      <span className={styles.words}>
        <span className={styles.where}>{where}</span>
        {hit.secret ? (
          <span className={styles.secret}>{t('Có khớp trong ô bí mật')}</span>
        ) : (
          <Excerpt hit={hit} on={isOn(row, skipped)} />
        )}
      </span>
    </>
  );
}

/** Thanh bên hẹp, nên chỉ giữ vài chữ đứng trước để chỗ khớp luôn nằm trong tầm nhìn. */
const LEAD = 18;

function Excerpt({ hit: { before, text, after, next }, on }: { hit: SearchHit; on: boolean }) {
  const letters = [...before];
  const lead = letters.length > LEAD ? `…${letters.slice(-LEAD).join('')}` : before;
  const isReplaced = next !== null && on;
  return (
    <code className={styles.excerpt}>
      {lead}
      {isReplaced ? (
        <>
          <del>{text}</del>
          <ins>{next}</ins>
        </>
      ) : (
        <mark>{text}</mark>
      )}
      {after}
    </code>
  );
}
