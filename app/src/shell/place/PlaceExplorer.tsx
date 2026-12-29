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
  /** The collection or folder currently inside, also where it will save. `null` means the collection list. */
  at: string | null;
  onGo: (id: string | null) => void;
  creating: boolean;
  onStart: () => void;
  /** An empty string means stop creating. */
  onCreate: (name: string) => Promise<unknown>;
  /** The words in front of the path, "Save to" by default. */
  label?: string | undefined;
  /** Picks in a workspace other than the open one. */
  places?: Places | undefined;
  /** Items that cannot be picked as the place, along with everything inside them. */
  without?: string[] | undefined;
}

/** Go into collections and folders to choose where to save, and see what is already there. */
export function PlaceExplorer(props: Props) {
  const { at, onGo, creating, onStart, onCreate, places, without = [] } = props;
  const label = props.label ?? t('Save to');
  const here = useTree();
  const tree = places ?? (here as Places);
  const { collections, nodes } = without.length
    ? withoutNodes(tree.collections, tree.nodes as Record<string, TreeNode>, without)
    : (tree as { collections: string[]; nodes: Record<string, TreeNode> });
  const [query, setQuery] = useState('');
  const box = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const path = pathTo(at, nodes);
  const wanted = query.trim();
  const inside = at ? (nodes[at]?.children ?? []) : collections;
  const shown = wanted
    ? findPlaces(wanted, collections, nodes)
    : inside.flatMap((id) => nodes[id] ?? []);

  // The pressed row disappears with the old list. If focus was there, move it to the new list.
  const isInList = useRef(false);
  // The first step of the path is gone once there, and it may be what was pressed.
  const wasInPath = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: runs on entering another place
  useLayoutEffect(() => {
    if (!isInList.current) {
      if (wasInPath.current && isAdrift()) first(box.current)?.focus();
      return;
    }
    isInList.current = false;
    (rowsIn(list.current)[0] ?? list.current)?.focus();
    list.current?.scrollTo({ top: 0 });
  }, [at]);
  // The name field leaves with the keyboard in it. Escape gives it back to what opened the field, and a
  // new place starts from the search field, one arrow away from what is inside.
  const opener = useRef<Element | null>(null);
  const wasMade = useRef(false);
  const wasCreating = useRef(false);
  useLayoutEffect(() => {
    const isOver = wasCreating.current && !creating;
    wasCreating.current = creating;
    if (!isOver || !isAdrift()) return;
    const from = wasMade.current ? null : opener.current;
    if (from instanceof HTMLElement && !isAdrift(from)) from.focus();
    else first(box.current)?.focus();
  }, [creating]);
  const go = (id: string | null) => {
    isInList.current = list.current?.contains(document.activeElement) ?? false;
    wasInPath.current = false;
    setQuery('');
    onGo(id);
  };

  const climb = (id: string | null) => {
    go(id);
    wasInPath.current = true;
  };
  const create = async (name: string) => {
    wasMade.current = name !== '';
    await onCreate(name);
  };

  const move = (event: KeyboardEvent) => {
    if (event.target instanceof HTMLInputElement) return;
    const rows = rowsIn(list.current);
    const index = rows.indexOf(document.activeElement as HTMLElement);
    const to = { ArrowDown: index + 1, ArrowUp: index - 1, Home: 0, End: rows.length - 1 }[
      event.key
    ];
    if (event.key === 'ArrowUp' && index === 0) first(box.current)?.focus();
    else if (to !== undefined) rows[Math.min(Math.max(to, 0), rows.length - 1)]?.focus();
    else if (event.key === 'ArrowRight' && index >= 0) rows[index]?.click();
    // Nothing to go into: this is the place, as the words here say.
    else if (event.key === 'Enter' && at && !rows.length)
      list.current?.closest('form')?.requestSubmit();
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
          <span className={styles.unset}>{t('Select a collection or folder')}</span>
        )}
        {path.length > 0 && (
          <button type="button" className={styles.crumb} onClick={() => climb(null)}>
            {t('Collections')}
          </button>
        )}
        {path.map((node, index) => (
          <Fragment key={node.id}>
            <ChevronRight size={12} aria-hidden />
            <button
              type="button"
              className={styles.crumb}
              title={namedOr(node.name)}
              aria-current={index === path.length - 1 ? 'location' : undefined}
              onClick={() => climb(node.id)}
            >
              <ItemName name={node.name} />
            </button>
          </Fragment>
        ))}
      </nav>
      {collections.length === 0 && !creating ? (
        <div ref={box} className={clsx(styles.box, styles.none)}>
          <EmptyState
            icon={Library}
            title={t("You don't have any collections yet")}
            actions={
              <Button variant="primary" onClick={onStart}>
                {t('Create collection')}
              </Button>
            }
          >
            {t('Collections group related requests, so they are easier to find and run together.')}
          </EmptyState>
        </div>
      ) : (
        <div ref={box} className={styles.box}>
          <SearchField
            className={styles.search}
            lead={<ListFilter size={14} aria-hidden />}
            label={t('Find a collection or folder')}
            value={query}
            onChange={setQuery}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return;
              const first = rowsIn(list.current)[0];
              if (event.key === 'ArrowDown') first?.focus();
              // Enter goes into the first result. With nothing typed and a place already picked it is
              // left to the form, which takes that place.
              else if (event.key === 'Enter' && wanted) first?.click();
              else if (event.key !== 'Enter' || at) return;
              event.preventDefault();
            }}
          />
          {/* biome-ignore lint/a11y/noStaticElementInteractions: arrow keys move between the inner buttons */}
          <div
            ref={list}
            className={styles.list}
            data-mixed={shown.some((node) => !canHold(node)) || undefined}
            tabIndex={-1}
            onKeyDown={move}
          >
            {creating && (
              <NewRow key={at} inside={at !== null} start={wanted} from={opener} onDone={create} />
            )}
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
                {wanted ? t('Nothing matches') : t('Nothing here yet. It will go here.')}
              </p>
            )}
          </div>
        </div>
      )}
    </div>
  );
}

/** What had the keyboard has left the page. */
const isAdrift = (now = document.activeElement) =>
  !now?.isConnected || now === document.body || now.matches('[data-dialog]');

/** The search field, or the only button when there is nothing to search. */
const first = (box: HTMLElement | null) => box?.querySelector<HTMLElement>('input, button');

const rowsIn = (list: HTMLElement | null) => [
  ...(list?.querySelectorAll<HTMLElement>('button[data-place]') ?? []),
];

interface RowProps {
  node: TreeNode;
  /** The containing place, only said when search results come from several places. */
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
  // Requests are there to show what is inside; nothing can be put into them.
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
  /** The suggested name is the searched text not found. */
  start: string;
  /** Filled with what had the keyboard before the name field took it. */
  from: { current: Element | null };
  onDone: (name: string) => Promise<unknown>;
}

function NewRow({ inside, start, from, onDone }: NewRowProps) {
  const [name, setName] = useState(() => {
    from.current = document.activeElement;
    return start;
  });
  // A second Enter before the engine answers would create the place twice.
  const isSending = useRef(false);
  const done = async (name: string) => {
    if (isSending.current) return;
    isSending.current = true;
    await onDone(name);
    isSending.current = false;
  };
  const label = inside ? t('New folder name') : t('New collection name');
  return (
    <div className={clsx(styles.row, styles.new)}>
      <span className={styles.icon}>
        <ItemIcon
          node={{ id: '', kind: inside ? 'folder' : 'collection', method: null, color: null }}
          column
        />
      </span>
      <input
        // biome-ignore lint/a11y/noAutofocus: this field appears only when the user just asked to type a name
        autoFocus
        aria-label={label}
        placeholder={label}
        value={name}
        onChange={(event) => setName(event.target.value)}
        onBlur={() => !name.trim() && void done('')}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key !== 'Enter' && event.key !== 'Escape') return;
          // Do not let Enter submit the whole dialog, or Esc close it.
          event.preventDefault();
          event.stopPropagation();
          void done(event.key === 'Enter' ? name.trim() : '');
        }}
      />
      <Button
        size="sm"
        variant="primary"
        disabled={!name.trim()}
        onClick={() => void done(name.trim())}
      >
        {t('Create')}
      </Button>
    </div>
  );
}
