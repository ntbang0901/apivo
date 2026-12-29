import { useLayoutEffect } from 'react';
import { create } from 'zustand';

/**
 * The section open in each tab's pane. The section last used in another tab is the default for a new one; a
 * tab already shown keeps its own. An empty string means the tab keeps the pane's default.
 */
const useSections = create<{ own: Record<string, string>; last: Record<string, string> }>(() => ({
  own: {},
  last: {},
}));

export function useSection(
  kind: string,
  id: string,
  initial: string,
): [string, (section: string) => void] {
  const key = `${kind} ${id}`;
  const current = useSections(({ own, last }) => own[key] ?? last[kind] ?? '') || initial;
  useLayoutEffect(() => {
    const { own, last } = useSections.getState();
    if (own[key] === undefined) {
      useSections.setState({ own: { ...own, [key]: last[kind] ?? '' } });
    }
  }, [key, kind]);
  return [current, (section) => showSection(kind, id, section)];
}

/** The section open, or about to be, in a pane. `undefined` when nobody chose one. */
export function openSection(kind: string, id: string): string | undefined {
  const { own, last } = useSections.getState();
  return (own[`${kind} ${id}`] ?? last[kind]) || undefined;
}

export function showSection(kind: string, id: string, section: string): void {
  useSections.setState(({ own, last }) => ({
    own: { ...own, [`${kind} ${id}`]: section },
    last: { ...last, [kind]: section },
  }));
}
