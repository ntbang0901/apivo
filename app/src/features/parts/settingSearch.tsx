import { createContext, type ReactNode, useContext, useMemo } from 'react';
import { includesWords } from '@/search/match';

interface Search {
  query: string;
  /** The page and group names holding this row, so typing a page name brings up the whole page. */
  place: string;
}

const Context = createContext<Search>({ query: '', place: '' });

/** Inside, only rows matching `query` still show. */
export function SettingSearch({
  query,
  place,
  children,
}: {
  query?: string;
  place: string;
  children: ReactNode;
}) {
  const outer = useContext(Context);
  const value = useMemo(
    () => ({ query: query ?? outer.query, place: `${outer.place} ${place}` }),
    [query, place, outer],
  );
  return <Context value={value}>{children}</Context>;
}

export const useIsSearching = (): boolean => useContext(Context).query.trim() !== '';

export function useFitsSearch(title: string, hint = ''): boolean {
  const { query, place } = useContext(Context);
  return includesWords(query, `${title} ${hint} ${place}`);
}
