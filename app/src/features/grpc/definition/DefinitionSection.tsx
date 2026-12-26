import { FolderTree, RotateCw } from 'lucide-react';
import { t } from '@/i18n';
import { amendItem, editDoc, useDoc } from '@/state/docs';
import { useParent } from '@/state/inherited';
import { pathTo, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Spinner } from '@/ui/Spinner';
import { toast, toastError } from '@/ui/toast';
import { readDefinition, useDefinitions } from '../definitions';
import styles from './Definition.module.css';
import { DefinitionEditor } from './DefinitionEditor';

/** Mục Định nghĩa của một request gRPC. */
export function DefinitionSection({ id }: { id: string }) {
  const doc = useDoc<'grpc'>(id);
  const definition = useDefinitions((all) => all[id]);
  const parent = useParent(id);
  const collection = useTree(({ nodes }) => (parent ? pathTo(parent, nodes)[0]?.id : undefined));
  if (!doc) return null;
  const view = definition?.view;
  const own = doc.definition;
  const above = view?.from
    ? t('Dùng file của {name}', { name: view.from })
    : t('Chưa cấp nào đặt file, nên app hỏi server');
  const shareable = collection && own && !own.reflection && own.files.length > 0;
  const share = async () => {
    try {
      await amendItem<'collection'>(collection ?? '', (now) => ({
        ...now,
        grpc: { definition: own },
      }));
      editDoc<'grpc'>(id, { definition: null });
      toast(t('Cả collection đã dùng những file này'), { kind: 'ok' });
    } catch (error) {
      toastError(t('Chưa đặt được cho collection'), error);
    }
  };
  return (
    <div className={styles.section}>
      <DefinitionEditor
        value={own}
        onChange={(next) => editDoc<'grpc'>(id, { definition: next })}
        above={above}
        // Chỗ hỏng của file cấp trên cũng hiện ở đây, vì request này không gọi được vì nó.
        problems={view?.problems ?? []}
      />
      <div className={styles.tools}>
        {shareable && (
          <Button size="sm" icon={FolderTree} onClick={() => void share()}>
            {t('Dùng cho cả collection')}
          </Button>
        )}
        <Button
          size="sm"
          variant="ghost"
          icon={RotateCw}
          disabled={definition?.loading}
          onClick={() => void readDefinition(id, { ask: true, refresh: true })}
        >
          {t('Tải lại định nghĩa')}
        </Button>
        {definition?.loading && <Spinner size={14} />}
        {view && view.services.length > 0 && (
          <span className={styles.hint} role="status">
            {t('{count} method', {
              count: view.services.reduce((sum, service) => sum + service.methods.length, 0),
            })}
          </span>
        )}
      </div>
    </div>
  );
}
