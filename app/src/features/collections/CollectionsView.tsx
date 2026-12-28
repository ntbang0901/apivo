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
          label={t('New collection')}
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
          title={t('No collections yet')}
          actions={
            <>
              <Button icon={Plus} onClick={() => void addCollection()}>
                {t('Create collection')}
              </Button>
              <Button icon={LayoutTemplate} onClick={() => runCommand('template.use')}>
                {t('Create from a template…')}
              </Button>
              <Button icon={FolderInput} onClick={() => runCommand('import.open')}>
                {t('Import from a file')}
              </Button>
            </>
          }
        >
          {t(
            'A collection groups the requests of one API and holds their shared auth and variables.',
          )}
        </EmptyState>
      )}
    </SidebarFrame>
  );
}
