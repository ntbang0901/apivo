import { FolderInput, LayoutTemplate, Library, Plus } from 'lucide-react';
import { t } from '@/i18n';
import { runCommand } from '@/shell/registry';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { useDrafts } from '@/state/drafts';
import { useTree } from '@/state/tree';
import { Button, IconButton } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { addCollection } from './actions';
import styles from './CollectionsView.module.css';
import { Tree } from './Tree';

export function CollectionsView() {
  const isEmpty = useTree((state) => state.collections.length === 0);
  const hasDrafts = useDrafts().length > 0;
  return (
    <SidebarFrame
      title="Collections"
      actions={
        <IconButton
          label={t('Collection mới')}
          icon={Plus}
          size="sm"
          onClick={() => void addCollection()}
        />
      }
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
