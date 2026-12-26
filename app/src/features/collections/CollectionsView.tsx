import {
  ChevronsDownUp,
  ChevronsUpDown,
  ClipboardPaste,
  FolderInput,
  LayoutTemplate,
  Library,
  MoreHorizontal,
  Plus,
  Trash2,
} from 'lucide-react';
import { t } from '@/i18n';
import { runCommand } from '@/shell/registry';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { useDrafts } from '@/state/drafts';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { addCollection } from './actions';
import styles from './CollectionsView.module.css';
import { canPaste, paste } from './clipboard';
import { FilterBar } from './FilterBar';
import { Tree } from './Tree';
import { type CollectionOrder, closeEverything, openEverything, useCollectionOrder } from './view';

export function CollectionsView() {
  const isEmpty = useTree((state) => state.collections.length === 0);
  const hasDrafts = useDrafts().length > 0;
  const [order, setOrder] = useCollectionOrder();
  const view = (value: CollectionOrder, label: string): MenuEntry => ({
    label,
    checked: order === value,
    onSelect: () => setOrder(value),
  });
  return (
    <SidebarFrame
      title="Collections"
      actions={
        <>
          <IconButton
            label={t('Collection mới')}
            icon={Plus}
            size="sm"
            onClick={() => void addCollection()}
          />
          <Menu
            align="end"
            items={() => [
              {
                label: t('Tạo từ mẫu…'),
                icon: LayoutTemplate,
                onSelect: () => runCommand('template.use'),
              },
              '-',
              { label: t('Mở hết'), icon: ChevronsUpDown, onSelect: openEverything },
              { label: t('Thu gọn hết'), icon: ChevronsDownUp, onSelect: closeEverything },
              canPaste(null) && '-',
              canPaste(null) && {
                label: t('Dán'),
                icon: ClipboardPaste,
                onSelect: () => void paste(null),
              },
              '-',
              { heading: t('Thứ tự các collection') },
              view('manual', t('Tự sắp')),
              view('name', t('Theo tên')),
              view('recent', t('Mới dùng trước')),
              '-',
              { label: t('Thùng rác'), icon: Trash2, onSelect: () => runCommand('trash.open') },
            ]}
          >
            <IconButton label={t('Việc khác với cây')} icon={MoreHorizontal} size="sm" />
          </Menu>
        </>
      }
      filter={(!isEmpty || hasDrafts) && <FilterBar />}
    >
      {(!isEmpty || hasDrafts) && (
        <div className={isEmpty ? styles.few : styles.full}>
          <Tree />
        </div>
      )}
      {isEmpty && (
        <EmptyState
          icon={Library}
          title={t('Chưa có collection')}
          actions={
            <>
              <Button icon={Plus} onClick={() => void addCollection()}>
                {t('Tạo collection')}
              </Button>
              <Button icon={LayoutTemplate} onClick={() => runCommand('template.use')}>
                {t('Tạo từ mẫu…')}
              </Button>
              <Button icon={FolderInput} onClick={() => runCommand('import.open')}>
                {t('Nhập từ file')}
              </Button>
            </>
          }
        >
          {t('Collection gom các request của cùng một API, và giữ xác thực, biến dùng chung.')}
        </EmptyState>
      )}
    </SidebarFrame>
  );
}
