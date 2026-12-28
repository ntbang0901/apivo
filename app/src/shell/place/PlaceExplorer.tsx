import clsx from 'clsx';
import { ChevronRight, Library, ListFilter } from 'lucide-react';
import { Fragment, type KeyboardEvent, useLayoutEffect, useRef, useState } from 'react';
import type { Places, TreeNode } from '@/engine/api';
import { t } from '@/i18n';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { ItemIcon } from '../ItemIcon';
import styles from './PlaceExplorer.module.css';
import { canHold, findPlaces, pathTo, withoutNodes } from './places';

interface Props {
  /** Collection hoặc folder đang ở trong, cũng là nơi sẽ lưu vào. `null` là danh sách collection. */
  at: string | null;
  onGo: (id: string | null) => void;
  creating: boolean;
  onStart: () => void;
  /** Chuỗi rỗng là thôi không tạo nữa. */
  onCreate: (name: string) => void;
  /** The words in front of the path, "Save to" by default. */
  label?: string | undefined;
  /** Picks in a workspace other than the open one. */
  places?: Places | undefined;
  /** Items that cannot be picked as the place, along with everything inside them. */
  without?: string[] | undefined;
}

/** Đi vào từng collection, folder để chọn nơi lưu, và thấy ở đó đã có gì. */
export function PlaceExplorer(props: Props) {
  const { at, onGo, creating, onStart, onCreate, places, without = [] } = props;
  const label = props.label ?? t('Lưu vào');
  const here = useTree();
  const tree = places ?? (here as Places);
  const { collections, nodes } = without.length
    ? withoutNodes(tree.collections, tree.nodes as Record<string, TreeNode>, without)
    : (tree as { collections: string[]; nodes: Record<string, TreeNode> });
  const [query, setQuery] = useState('');
  const list = useRef<HTMLDivElement>(null);
  const path = pathTo(at, nodes);
  const wanted = query.trim();
  const inside = at ? (nodes[at]?.children ?? []) : collections;
  const shown = wanted
    ? findPlaces(wanted, collections, nodes)
    : inside.flatMap((id) => nodes[id] ?? []);

  // Dòng vừa bấm biến mất cùng danh sách cũ. Phím đang ở đó thì đưa sang danh sách mới.
  const isInList = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: chạy mỗi khi vào một nơi khác
  useLayoutEffect(() => {
    if (!isInList.current) return;
    isInList.current = false;
    (rowsIn(list.current)[0] ?? list.current)?.focus();
    list.current?.scrollTo({ top: 0 });
  }, [at]);
  const go = (id: string | null) => {
    isInList.current = list.current?.contains(document.activeElement) ?? false;
    setQuery('');
    onGo(id);
  };

  const move = (event: KeyboardEvent) => {
    if (event.target instanceof HTMLInputElement) return;
    const rows = rowsIn(list.current);
    const index = rows.indexOf(document.activeElement as HTMLElement);
    const to = { ArrowDown: index + 1, ArrowUp: index - 1, Home: 0, End: rows.length - 1 }[
      event.key
    ];
    if (to !== undefined) rows[Math.min(Math.max(to, 0), rows.length - 1)]?.focus();
    else if (event.key === 'ArrowRight' && index >= 0) rows[index]?.click();
    else if (at && !wanted && (event.key === 'ArrowLeft' || event.key === 'Backspace')) {
      go(path.at(-2)?.id ?? null);
    } else return;
    event.preventDefault();
  };

  return (
    <div className={styles.explorer}>
      <nav className={styles.path} aria-label={label}>
        <span className={styles.lead}>{label}</span>
        {path.length === 0 && (
          <span className={styles.unset}>{t('Chọn một collection hoặc folder')}</span>
        )}
        {path.length > 0 && (
          <button type="button" className={styles.crumb} onClick={() => go(null)}>
            {t('Collection')}
          </button>
        )}
        {path.map((node, index) => (
          <Fragment key={node.id}>
            <ChevronRight size={12} aria-hidden />
            <button
              type="button"
              className={styles.crumb}
              aria-current={index === path.length - 1 ? 'location' : undefined}
              onClick={() => go(node.id)}
            >
              <ItemName name={node.name} />
            </button>
          </Fragment>
        ))}
      </nav>
      {collections.length === 0 && !creating ? (
        <div className={clsx(styles.box, styles.none)}>
          <EmptyState
            icon={Library}
            title={t('Chưa có collection nào')}
            actions={
              <Button variant="primary" onClick={onStart}>
                {t('Tạo collection')}
              </Button>
            }
          >
            {t('Collection gom các request liên quan lại một chỗ, để dễ tìm và chạy cùng nhau.')}
          </EmptyState>
        </div>
      ) : (
        <div className={styles.box}>
          <SearchField
            className={styles.search}
            lead={<ListFilter size={14} aria-hidden />}
            label={t('Tìm collection hoặc folder')}
            value={query}
            onChange={setQuery}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return;
              const first = rowsIn(list.current)[0];
              if (event.key === 'ArrowDown') first?.focus();
              // Enter ở ô tìm là chọn kết quả đầu, không phải lưu cả hộp.
              else if (event.key === 'Enter' && wanted) first?.click();
              else if (event.key !== 'Enter') return;
              event.preventDefault();
            }}
          />
          {/* biome-ignore lint/a11y/noStaticElementInteractions: phím mũi tên đi giữa các nút bên trong */}
          <div
            ref={list}
            className={styles.list}
            data-mixed={shown.some((node) => !canHold(node)) || undefined}
            tabIndex={-1}
            onKeyDown={move}
          >
            {creating && <NewRow key={at} inside={at !== null} start={wanted} onDone={onCreate} />}
            {shown.map((node) => (
              <Row
                key={node.id}
                node={node}
                path={wanted ? pathTo(node.parent, nodes) : []}
                onGo={() => go(node.id)}
              />
            ))}
            {shown.length === 0 && !creating && (
              <p className={styles.empty}>
                {wanted
                  ? t('Không tìm thấy gì khớp')
                  : t('Chưa có gì ở đây, sẽ đặt thẳng vào đây.')}
              </p>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

const rowsIn = (list: HTMLElement | null) => [
  ...(list?.querySelectorAll<HTMLElement>('button[data-place]') ?? []),
];

interface RowProps {
  node: TreeNode;
  /** Nơi chứa nó, chỉ nói khi kết quả tìm nằm lẫn từ nhiều nơi. */
  path: TreeNode[];
  onGo: () => void;
}

function Row({ node, path, onGo }: RowProps) {
  const inner = (
    <>
      <span className={styles.icon}>
        <ItemIcon node={node} column />
      </span>
      <span className={styles.name}>
        <ItemName name={node.name} />
        {path.length > 0 && <small>{path.map(({ name }) => namedOr(name)).join(' / ')}</small>}
      </span>
    </>
  );
  // Request đứng đó để biết trong này đã có gì, không đặt gì vào nó được.
  if (!canHold(node)) return <div className={clsx(styles.row, styles.leaf)}>{inner}</div>;
  return (
    <button type="button" data-place className={styles.row} onClick={onGo}>
      {inner}
      <ChevronRight size={14} className={styles.forward} aria-hidden />
    </button>
  );
}

interface NewRowProps {
  inside: boolean;
  /** Tên gợi sẵn, là chữ đang tìm mà chưa thấy. */
  start: string;
  onDone: (name: string) => void;
}

function NewRow({ inside, start, onDone }: NewRowProps) {
  const [name, setName] = useState(start);
  const label = inside ? t('Tên folder mới') : t('Tên collection mới');
  return (
    <div className={clsx(styles.row, styles.new)}>
      <span className={styles.icon}>
        <ItemIcon
          node={{ id: '', kind: inside ? 'folder' : 'collection', method: null, color: null }}
          column
        />
      </span>
      <input
        // biome-ignore lint/a11y/noAutofocus: ô này chỉ hiện ra khi người dùng vừa bấm để gõ tên
        autoFocus
        aria-label={label}
        placeholder={label}
        value={name}
        onChange={(event) => setName(event.target.value)}
        onBlur={() => !name.trim() && onDone('')}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key !== 'Enter' && event.key !== 'Escape') return;
          // Đừng để Enter gửi cả hộp thoại, hay Esc đóng nó.
          event.preventDefault();
          event.stopPropagation();
          onDone(event.key === 'Enter' ? name.trim() : '');
        }}
      />
      <Button
        size="sm"
        variant="primary"
        disabled={!name.trim()}
        onClick={() => onDone(name.trim())}
      >
        {t('Tạo')}
      </Button>
    </div>
  );
}
