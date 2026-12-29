import clsx from 'clsx';
import {
  ChevronRight,
  FilePen,
  Flag,
  Link2,
  Link2Off,
  MoreHorizontal,
  Star,
  TriangleAlert,
} from 'lucide-react';
import type { TreeNode } from '@/engine/api';
import { renameExample } from '@/features/parts/examples';
import { rename } from '@/features/parts/items';
import { fromEngine, t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { Parts } from '@/shell/Parts';
import { IconButton } from '@/ui/Button';
import { ItemName, namedOr } from '@/ui/ItemName';
import { StatusBadge } from '@/ui/Labels';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { RenameInput } from '@/ui/RenameInput';
import { Tooltip } from '@/ui/Tooltip';
import { renameDraft } from './drafts';
import type { DropSide, Row } from './rows';
import styles from './Tree.module.css';
import { setStarred, useTreeView } from './view';

interface Props {
  row: Row;
  top: number;
  selected: boolean;
  /** Open in the current tab. */
  current: boolean;
  renaming: boolean;
  /** Has unsaved changes. */
  unsaved: boolean;
  starred: boolean;
  /** The row the arrow keys are on, so Tab from the tree can reach its buttons. */
  isCursor: boolean;
  drop: DropSide | null;
  dragging: boolean;
  menu: (row: Row) => MenuEntry[];
}

export function TreeRow(props: Props) {
  const { row, top, selected, current, renaming, drop, dragging, menu, ...marks } = props;
  const { type, key, depth, open, place, count } = row;
  const isCollection = type === 'item' && row.node.kind === 'collection';
  const canDrag = type !== 'empty' && type !== 'drafts' && !renaming;
  return (
    // biome-ignore lint/a11y/useFocusableInteractive: the tree holds focus and reports the current row with aria-activedescendant
    <div
      id={`tree-${key}`}
      role="treeitem"
      data-key={key}
      data-drop={drop ?? undefined}
      data-dragging={dragging || undefined}
      aria-level={depth + 1}
      aria-posinset={place}
      aria-setsize={count}
      aria-selected={selected}
      aria-expanded={open ?? undefined}
      draggable={canDrag}
      className={clsx(
        styles.row,
        current && styles.current,
        type === 'empty' && styles.empty,
        isCollection && styles.pinnable,
      )}
      style={{ transform: `translateY(${top}px)`, paddingLeft: 7 + depth * 14 }}
    >
      <span data-chevron className={styles.chevron}>
        {open !== null && (
          <ChevronRight
            size={12}
            strokeWidth={1.2}
            absoluteStrokeWidth
            aria-hidden
            className={clsx(open && styles.open)}
          />
        )}
      </span>
      {type === 'empty' ? (
        <span>{t('Empty. Click to add a request')}</span>
      ) : (
        <>
          <Icon row={row} />
          {renaming ? (
            <RenameInput name={rawName(row)} onDone={(name) => finishRename(row, name)} />
          ) : (
            <span className={styles.name}>
              <ItemName name={rawName(row)} />
            </span>
          )}
          {type === 'drafts' && <span className={styles.count}>{row.node.children.length}</span>}
          {type === 'item' && <Marks node={row.node} {...marks} />}
          {type === 'item' && <Parts of="itemMarks" id={row.node.id} />}
          {row.example?.baseline && (
            <Tooltip content={t('The baseline of this request, every send is compared with it')}>
              <Flag size={12} role="img" aria-label={t('Baseline')} className={styles.mark} />
            </Tooltip>
          )}
          {!renaming && isCollection && (
            <Pin
              id={row.node.id}
              name={namedOr(rawName(row))}
              pinned={marks.starred}
              isCursor={marks.isCursor}
            />
          )}
          {!renaming && <More name={namedOr(rawName(row))} items={() => menu(row)} />}
        </>
      )}
    </div>
  );
}

const rawName = ({ type, node, example }: Row): string =>
  type === 'drafts' ? t('Drafts') : (example?.name ?? node.name);

function Icon({ row: { type, node, example, open } }: { row: Row }) {
  if (type === 'drafts') return <FilePen size={14} strokeWidth={1.2} absoluteStrokeWidth />;
  if (example) return <StatusBadge status={example.status} />;
  // Collections are at the top level, so their names say enough; an icon would only add noise.
  if (node.kind === 'collection') return null;
  return <ItemIcon node={node} open={open === true} />;
}

interface MarksProps {
  node: TreeNode;
  unsaved: boolean;
  starred: boolean;
}

function Marks({ node, unsaved, starred }: MarksProps) {
  const { problem, status, link } = node;
  return (
    <>
      {problem && (
        <Tooltip content={`${problem.path}: ${fromEngine(problem.message)}`}>
          <TriangleAlert size={13} aria-label={t('Broken file')} className={styles.broken} />
        </Tooltip>
      )}
      {link &&
        (link.lost ? (
          <Tooltip content={t("Can't find the original this request follows")}>
            <Link2Off size={13} aria-label={t('Original missing')} className={styles.broken} />
          </Tooltip>
        ) : (
          <Link2 size={13} aria-label={t('Follows another request')} className={styles.mark} />
        ))}
      {starred && node.kind !== 'collection' && (
        <Star size={12} aria-label={t('Starred')} className={styles.star} />
      )}
      {unsaved && (
        <span role="img" aria-label={t('Unsaved')} title={t('Unsaved')} className={styles.dot} />
      )}
      {status && <span className={styles.status}>{status}</span>}
    </>
  );
}

/** Pins a collection to the top with one click. Once pinned the star shows at rest too, in the same place. */
function Pin({
  id,
  name,
  pinned,
  isCursor,
}: {
  id: string;
  name: string;
  pinned: boolean;
  isCursor: boolean;
}) {
  return (
    <span className={styles.pin}>
      <IconButton
        // The button's name is read as part of the row name, so with a star it says exactly that.
        label={pinned ? t('Starred') : t('Star {name}', { name })}
        tooltip={pinned ? t('Unstar') : undefined}
        icon={Star}
        size="sm"
        tabIndex={isCursor ? 0 : -1}
        className={clsx(pinned && styles.pinned)}
        onKeyDown={(event) => event.stopPropagation()}
        onDoubleClick={(event) => event.stopPropagation()}
        onClick={(event) => {
          event.stopPropagation();
          setStarred([id], !pinned);
        }}
      />
    </span>
  );
}

function More({ name, items }: { name: string; items: () => MenuEntry[] }) {
  return (
    <span className={styles.more}>
      <Menu align="end" items={items}>
        <IconButton
          label={t('More actions for {name}', { name })}
          icon={MoreHorizontal}
          size="sm"
          tabIndex={-1}
          onClick={(event) => event.stopPropagation()}
        />
      </Menu>
    </span>
  );
}

function finishRename({ type, node, example }: Row, name: string | null): void {
  useTreeView.setState({ renaming: null });
  if (!name) return;
  if (type === 'draft') renameDraft(node.id, name);
  else if (example) void renameExample(node.id, example.id, name);
  else void rename(node.id, name);
}
