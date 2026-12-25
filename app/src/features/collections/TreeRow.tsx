import clsx from 'clsx';
import { ChevronRight, MoreHorizontal, TriangleAlert } from 'lucide-react';
import { rename } from '@/features/parts/items';
import { t } from '@/i18n';
import { ItemIcon } from '@/shell/ItemIcon';
import { IconButton } from '@/ui/Button';
import { StatusBadge } from '@/ui/Labels';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { RenameInput } from '@/ui/RenameInput';
import { Tooltip } from '@/ui/Tooltip';
import type { DropSide, Row } from './rows';
import styles from './Tree.module.css';
import { useTreeView } from './view';

interface Props {
  row: Row;
  top: number;
  selected: boolean;
  /** Đang mở trong tab hiện tại. */
  current: boolean;
  renaming: boolean;
  drop: DropSide | null;
  menu: (ids: string[]) => MenuEntry[];
}

export function TreeRow({ row, top, selected, current, renaming, drop, menu }: Props) {
  const { key, node, example, empty, depth, open } = row;
  return (
    // biome-ignore lint/a11y/useFocusableInteractive: cây giữ focus và báo dòng hiện tại bằng aria-activedescendant
    <div
      id={`tree-${key}`}
      role="treeitem"
      data-key={key}
      data-drop={drop ?? undefined}
      aria-level={depth + 1}
      aria-selected={selected}
      aria-expanded={open ?? undefined}
      draggable={!example && !empty && !renaming}
      className={clsx(styles.row, current && styles.current, empty && styles.empty)}
      style={{ transform: `translateY(${top}px)`, paddingLeft: 6 + depth * 14 }}
    >
      <span data-chevron className={styles.chevron}>
        {open !== null && (
          <ChevronRight size={13} aria-hidden className={clsx(open && styles.open)} />
        )}
      </span>
      {empty && <span>{t('Trống. Bấm để thêm request')}</span>}
      {example && (
        <>
          <StatusBadge status={example.status} />
          <span className={styles.name}>{example.name}</span>
        </>
      )}
      {!empty && !example && (
        <>
          <ItemIcon node={node} open={open === true} column />
          {renaming ? (
            <RenameInput name={node.name} onDone={(name) => finishRename(node.id, name)} />
          ) : (
            <span className={styles.name}>{node.name}</span>
          )}
          {node.problem && (
            <Tooltip content={`${node.problem.path}: ${node.problem.message}`}>
              <TriangleAlert size={13} aria-label={t('File bị hỏng')} className={styles.broken} />
            </Tooltip>
          )}
          {node.status && <span className={styles.status}>{node.status}</span>}
          {!renaming && (
            <span className={styles.more}>
              <Menu align="end" items={() => menu([node.id])}>
                <IconButton
                  label={t('Việc khác với {name}', { name: node.name })}
                  icon={MoreHorizontal}
                  size="sm"
                  tabIndex={-1}
                  onClick={(event) => event.stopPropagation()}
                />
              </Menu>
            </span>
          )}
        </>
      )}
    </div>
  );
}

function finishRename(id: string, name: string | null): void {
  useTreeView.setState({ renaming: null });
  if (name) void rename(id, name);
}
