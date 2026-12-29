import { useEffect, useState } from 'react';
import type { MockDoc, SyncChoice, SyncState } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { useVersion } from '../useVersion';

/**
 * Keeps the code in step with its source while the mock page is open. With unsaved edits it waits for saving,
 * so the file is not written under the typist.
 */
export function useSync(id: string, doc: MockDoc) {
  const [found, setFound] = useState<SyncState | null>(null);
  const changes = useVersion('itemsChanged', 'resync');
  const isDirty = useDocs(({ docs }) => docs[id]?.dirty ?? false);
  const from = doc.answers === 'code' && doc.from?.sync ? doc.from.ref : undefined;
  // A file or link is only reread on opening the page, or every save anywhere would download the link again.
  const inWorkspace = doc.from?.kind === 'collection' || doc.from?.kind === 'dataset';
  const version = inWorkspace ? changes : 0;

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `version` means the source may have changed
  useEffect(() => {
    if (from === undefined || isDirty) return;
    const isHere = whileHere();
    let isStale = false;
    call('mock.sync', { mock: id }).then(
      (next) => !isStale && isHere() && setFound(next),
      // The next change asks again.
      () => {},
    );
    return () => {
      isStale = true;
    };
  }, [id, from, isDirty, version]);

  const choose = async (how: SyncChoice) => {
    const next = await attempt(t("Couldn't update the code"), () =>
      call('mock.sync', { mock: id, how }),
    );
    if (next) setFound(next);
    return next !== null;
  };
  return { found: from === undefined ? null : found, choose };
}
