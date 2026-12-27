import { useEffect, useRef, useState } from 'react';
import type { KeystoreEntry, KeystoreView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { withStore } from './actions';

interface Listing {
  entries: KeystoreEntry[];
  next: string | null;
}

/** Danh sách của một chỗ trong kho. `after` là xin thêm trang sau. */
export function useListing(store: KeystoreView, at: string, query: string, round: number) {
  const [listing, setListing] = useState<Listing | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const current = useRef(0);
  const read = async (before: Listing | null) => {
    const mine = ++current.current;
    setBusy(true);
    setProblem(null);
    try {
      const page = await withStore(() =>
        call('keystore.browse', {
          id: store.id,
          at,
          query,
          ...(before?.next ? { after: before.next } : {}),
        }),
      );
      if (mine !== current.current) return;
      if (!page) setProblem(t('Cần đăng nhập mới xem được'));
      else setListing({ next: page.next, entries: [...(before?.entries ?? []), ...page.entries] });
    } catch (error) {
      if (mine === current.current) setProblem(errorMessage(error));
    } finally {
      if (mine === current.current) setBusy(false);
    }
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: `read` đổi theo đúng những thứ này
  useEffect(() => {
    setListing(null);
    // AWS tìm ở phía server, nên chờ người dùng gõ xong.
    const timer = setTimeout(() => void read(null), query ? 300 : 0);
    return () => clearTimeout(timer);
  }, [store.id, at, query, round]);
  return { listing, problem, busy, more: () => void read(listing) };
}
