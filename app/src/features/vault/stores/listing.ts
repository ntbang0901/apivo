import { useEffect, useRef, useState } from 'react';
import type { KeystoreEntry, KeystoreView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { withStore } from './actions';

interface Listing {
  entries: KeystoreEntry[];
  next: string | null;
}

/** The listing of one place in a store. `after` asks for the next page. */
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
      if (!page) setProblem(t('Sign in to see this'));
      else setListing({ next: page.next, entries: [...(before?.entries ?? []), ...page.entries] });
    } catch (error) {
      if (mine === current.current) setProblem(errorMessage(error));
    } finally {
      if (mine === current.current) setBusy(false);
    }
  };
  // biome-ignore lint/correctness/useExhaustiveDependencies: `read` changes exactly with these
  useEffect(() => {
    setListing(null);
    // AWS searches server side, so wait for the user to finish typing.
    const timer = setTimeout(() => void read(null), query ? 300 : 0);
    return () => clearTimeout(timer);
  }, [store.id, at, query, round]);
  return { listing, problem, busy, more: () => void read(listing) };
}
