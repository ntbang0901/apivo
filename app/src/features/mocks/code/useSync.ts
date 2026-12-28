import { useEffect, useState } from 'react';
import type { MockDoc, SyncChoice, SyncState } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { useVersion } from '../useVersion';

/**
 * Giữ code khớp với nguồn khi trang mock đang mở. Có bản đang sửa dở thì đợi lưu xong, kẻo ghi file
 * ngay dưới chân người đang gõ.
 */
export function useSync(id: string, doc: MockDoc) {
  const [found, setFound] = useState<SyncState | null>(null);
  const changes = useVersion('itemsChanged', 'resync');
  const isDirty = useDocs(({ docs }) => docs[id]?.dirty ?? false);
  const from = doc.answers === 'code' && doc.from?.sync ? doc.from.ref : undefined;
  // File hay link chỉ đọc lại khi mở trang, kẻo mỗi lần lưu ở đâu đó lại tải link một lần.
  const inWorkspace = doc.from?.kind === 'collection' || doc.from?.kind === 'dataset';
  const version = inWorkspace ? changes : 0;

  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` đổi nghĩa là nguồn có thể đã đổi
  useEffect(() => {
    if (from === undefined || isDirty) return;
    const isHere = whileHere();
    let isStale = false;
    call('mock.sync', { mock: id }).then(
      (next) => !isStale && isHere() && setFound(next),
      // Lần đổi sau hỏi lại.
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
