import {
  ChevronsDownUp,
  ChevronsUpDown,
  FolderInput,
  Library,
  MoreHorizontal,
  Plus,
} from 'lucide-react';
import { t } from '@/i18n';
import { findCommand, runCommand } from '@/shell/registry';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { addCollection } from './actions';
import { Tree } from './Tree';
import { openEverything, setOpen, useTreeView } from './view';

export function CollectionsView() {
  const roots = useTree((state) => state.collections);
  const query = useTreeView((state) => state.query);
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
                label: t('Mở hết'),
                icon: ChevronsUpDown,
                onSelect: () => openEverything(roots),
              },
              {
                label: t('Thu gọn hết'),
                icon: ChevronsDownUp,
                onSelect: () => setOpen(Object.keys(useTree.getState().nodes), false),
              },
            ]}
          >
            <IconButton label={t('Việc khác với cây')} icon={MoreHorizontal} size="sm" />
          </Menu>
        </>
      }
      filter={
        roots.length > 0 && (
          <SearchField
            label={t('Lọc theo tên, URL, method, nhãn')}
            value={query}
            onChange={(next) => useTreeView.setState({ query: next })}
          />
        )
      }
    >
      {roots.length ? (
        <Tree />
      ) : (
        <EmptyState
          icon={Library}
          title={t('Chưa có collection')}
          actions={
            <>
              <Button icon={Plus} onClick={() => void addCollection()}>
                {t('Tạo collection')}
              </Button>
              {findCommand('import.open') && (
                <Button icon={FolderInput} onClick={() => runCommand('import.open')}>
                  {t('Nhập từ Postman hay file khác')}
                </Button>
              )}
            </>
          }
        >
          {t('Collection gom các request của cùng một API, và giữ xác thực, biến dùng chung.')}
        </EmptyState>
      )}
    </SidebarFrame>
  );
}
