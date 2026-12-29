import { FolderTree, RotateCw } from 'lucide-react';
import type { GrpcDefinition } from '@/engine/api';
import { t } from '@/i18n';
import { amendItem, editDoc, useDoc } from '@/state/docs';
import { useParent } from '@/state/inherited';
import { showSection } from '@/state/sections';
import { openItem } from '@/state/tabs';
import { pathTo, useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Spinner } from '@/ui/Spinner';
import { toastError } from '@/ui/toast';
import { undoable } from '../../parts/undo';
import { readDefinition, useDefinitions } from '../definitions';
import styles from './Definition.module.css';
import { DefinitionEditor } from './DefinitionEditor';

/** The Definition section of a gRPC request. */
export function DefinitionSection({ id }: { id: string }) {
  const doc = useDoc<'grpc'>(id);
  const definition = useDefinitions((all) => all[id]);
  const parent = useParent(id);
  const collection = useTree(({ nodes }) => (parent ? pathTo(parent, nodes)[0]?.id : undefined));
  if (!doc) return null;
  const view = definition?.view;
  const own = doc.definition;
  const from = view?.from ?? null;
  const above =
    from === null
      ? t('No level sets files, so the app asks the server')
      : t('Use the files of {name}', { name: namedOr(from) });
  const shareable = collection && own && !own.reflection && own.files.length > 0;
  const holder =
    !own && view?.problems.length && parent
      ? pathTo(parent, useTree.getState().nodes).findLast((node) => node.name === view.from)
      : undefined;
  const change = (next: GrpcDefinition | null) => {
    editDoc<'grpc'>(id, { definition: next });
    // Copying files into an existing import path does not change the definition but changes what it reads.
    void readDefinition(id, { refresh: true });
  };
  const share = async () => {
    let before: GrpcDefinition | null = null;
    const give = (definition: GrpcDefinition | null) =>
      amendItem<'collection'>(collection ?? '', (now) => {
        before = now.grpc.definition;
        return { ...now, grpc: { definition } };
      });
    try {
      await give(own);
      const old = before;
      editDoc<'grpc'>(id, { definition: null });
      undoable(
        t('The whole collection now uses these files'),
        async () => {
          await give(old);
          editDoc<'grpc'>(id, { definition: own });
        },
        { description: old ? t('The definition the collection had was replaced.') : undefined },
      );
    } catch (error) {
      toastError(t('Could not set it on the collection'), error);
    }
  };
  return (
    <div className={styles.section}>
      <DefinitionEditor
        value={own}
        onChange={change}
        above={above}
        // Problems in a parent's files show here too, since this request cannot be called because of them.
        problems={view?.problems ?? []}
      />
      <div className={styles.tools}>
        {holder && (
          <Button
            size="sm"
            variant="primary"
            onClick={() => {
              openItem(holder.id);
              showSection('group', holder.id, 'grpc');
            }}
          >
            {t('Fix it in {name}', { name: namedOr(holder.name) })}
          </Button>
        )}
        {shareable && (
          <Button size="sm" icon={FolderTree} onClick={() => void share()}>
            {t('Use for the whole collection')}
          </Button>
        )}
        <Button
          size="sm"
          variant="ghost"
          icon={RotateCw}
          disabled={definition?.loading}
          onClick={() => void readDefinition(id, { ask: true, refresh: true })}
        >
          {t('Reload definition')}
        </Button>
        {definition?.loading && <Spinner size={14} />}
        {view && view.services.length > 0 && (
          <span className={styles.hint} role="status">
            {t('{count} {count:method|methods}', {
              count: view.services.reduce((sum, service) => sum + service.methods.length, 0),
            })}
          </span>
        )}
      </div>
    </div>
  );
}
