import { useEffect, useState } from 'react';
import type { GrpcDefinition, GrpcDefinitionView, GrpcDoc } from '@/engine/api';
import { call } from '@/engine/client';
import { formatNumber, t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { blankGrpc } from '../blank';
import { methodsOf } from '../definitions';
import styles from './Definition.module.css';
import { DefinitionEditor } from './DefinitionEditor';

/** The definition shared by every gRPC request in a collection or folder. */
export function GroupSection({ id }: { id: string }) {
  const doc = useDoc<'collection' | 'folder'>(id);
  const definition = doc?.grpc?.definition ?? null;
  const { view, reread } = useGroupDefinition(id, definition);
  if (!doc) return null;
  const change = (next: GrpcDefinition | null) => {
    editDoc<'folder'>(id, { grpc: { definition: next } });
    reread();
  };
  const count = methodsOf(view).length;
  // A collection is the root and has no parent to follow.
  const isRoot = doc.kind === 'collection';
  return (
    <div className={styles.section}>
      <p className={styles.hint}>
        {t('gRPC requests inside use this definition unless they set their own.')}
      </p>
      <DefinitionEditor
        value={definition}
        onChange={change}
        unset={isRoot ? t('Not set') : undefined}
        above={isRoot ? '' : t('This level sets nothing')}
        problems={view?.problems ?? []}
      />
      {count > 0 && (
        <p className={styles.hint} role="status">
          {t('{count} {count:method|methods}', { count: formatNumber(count) })}
        </p>
      )}
    </div>
  );
}

/** Reads this level's definition to report problems right where the files are set. */
function useGroupDefinition(id: string, definition: GrpcDefinition | null) {
  const [view, setView] = useState<GrpcDefinitionView | null>(null);
  // Copying files into an existing import path does not change the definition but changes what it reads.
  const [turn, setTurn] = useState(0);
  const key = JSON.stringify(definition);
  const reread = () => setTurn((now) => now + 1);
  useEffect(() => {
    window.addEventListener('focus', reread);
    return () => window.removeEventListener('focus', reread);
  });
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` is the definition, `turn` forces a reread
  useEffect(() => {
    let stale = false;
    const { kind: _, ...doc } = blankGrpc({ definition }) as GrpcDoc & { kind: 'grpc' };
    call('grpc.definition', { request: { doc, parent: id }, refresh: turn > 0 }).then(
      (found) => !stale && setView(found),
      // Failing to read only loses the early warning; calling the request still reports it.
      () => {},
    );
    return () => {
      stale = true;
    };
  }, [id, key, turn]);
  return { view, reread };
}
