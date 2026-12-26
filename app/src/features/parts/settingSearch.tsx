import { createContext, type ReactNode, useContext, useMemo } from 'react';
import { includesWords } from '@/search/match';

interface Search {
  query: string;
  /** Tên trang và tên nhóm đang chứa dòng này, để gõ tên trang là ra cả trang. */
  place: string;
}

const Context = createContext<Search>({ query: '', place: '' });

/** Bên trong chỉ còn hiện những dòng khớp với `query`. */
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
