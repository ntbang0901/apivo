import {
  ChevronsDownUp,
  ChevronsUpDown,
  ClipboardPaste,
  FolderDown,
  LayoutTemplate,
  MoreHorizontal,
  Plus,
  Trash2,
} from 'lucide-react';
import { useMemo } from 'react';
import { t } from '@/i18n';
import { barMenu } from '@/shell/bars';
import { contributions, findCommand, runCommand } from '@/shell/registry';
import { shortcutOf } from '@/shell/shortcuts';
import { isItem, useTree } from '@/state/tree';
import { IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { canPaste, paste } from './clipboard';
import { FilterBar } from './FilterBar';
import { matcher, NO_FILTER } from './filter';
import styles from './ItemsHead.module.css';
import { type CollectionOrder, closeEverything, openEverything, useCollectionOrder } from './view';

/** Số request khớp chữ đang lọc, ghi ở đầu mục Collections khi mục đang gập. */
export function useCollectionMatches(query: string): number {
  const nodes = useTree((state) => state.nodes);
  return useMemo(() => {
    if (!query.trim()) return 0;
    const match = matcher({ filter: { ...NO_FILTER, query }, unsaved: new Set() });
    return Object.values(nodes).filter(
      (node) => isItem(node.kind) && match.item(node, match.top).shown,
    ).length;
  }, [nodes, query]);
}

/** Hàng đầu của tab Mục: ô lọc chung, rồi tạo mới, nhập và những việc khác với cây. */
export function ItemsHead() {
  const [order, setOrder] = useCollectionOrder();
  const view = (value: CollectionOrder, label: string): MenuEntry => ({
    label,
    checked: order === value,
    onSelect: () => setOrder(value),
  });
  const creators = (): MenuEntry[] =>
    contributions('creators').map(({ title, icon, command, run }) => {
      const known = command ? findCommand(command) : undefined;
      return {
        label: title(),
        icon,
        shortcut: known && shortcutOf(known),
        onSelect: () => void run(),
      };
    });
  const more = (): MenuEntry[] => [
    {
      label: t('Tạo từ mẫu…'),
      icon: LayoutTemplate,
      onSelect: () => runCommand('template.use'),
    },
    '-',
    { label: t('Mở hết'), icon: ChevronsUpDown, onSelect: openEverything },
    { label: t('Thu gọn hết'), icon: ChevronsDownUp, onSelect: closeEverything },
    canPaste(null) && '-',
    canPaste(null) && { label: t('Dán'), icon: ClipboardPaste, onSelect: () => void paste(null) },
    '-',
    { heading: t('Thứ tự các collection') },
    view('manual', t('Tự sắp')),
    view('name', t('Theo tên')),
    view('recent', t('Mới dùng trước')),
    '-',
    { label: t('Ẩn hiện mục'), items: barMenu('rail') },
    { label: t('Thùng rác'), icon: Trash2, onSelect: () => runCommand('trash.open') },
  ];
  return (
    <div className={styles.head}>
      <FilterBar />
      <Menu items={creators}>
        <IconButton label={t('Tạo mới')} icon={Plus} size="sm" />
      </Menu>
      <IconButton
        label={t('Nhập dữ liệu')}
        icon={FolderDown}
        size="sm"
        onClick={() => runCommand('import.open')}
      />
      <Menu align="end" items={more}>
        <IconButton label={t('Việc khác với cây')} icon={MoreHorizontal} size="sm" />
      </Menu>
    </div>
  );
}
