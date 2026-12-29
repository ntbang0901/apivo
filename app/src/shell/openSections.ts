import { recall, remember, useMemory } from '@/state/memory';
import { contributions } from './registry';

export const OPEN_SECTIONS = 'open sections';

export const isSection = (id: string | null): boolean =>
  contributions('sidebar').some((view) => view.id === id && view.place === 'section');

/**
 * The sections open in the Items tab, the most recently used last. Never clicked, derived from the selected
 * sidebar section, Collections included.
 */
function sections(stored: string[] | null, sidebar: string | null): string[] {
  if (stored) return stored;
  return sidebar && sidebar !== 'collections' && isSection(sidebar)
    ? ['collections', sidebar]
    : ['collections'];
}

const current = () =>
  sections(
    recall<string[] | null>(OPEN_SECTIONS, null),
    recall<string | null>('sidebar', 'collections'),
  );

export function useOpenSections(): string[] {
  const [stored] = useMemory<string[] | null>(OPEN_SECTIONS, null);
  const [sidebar] = useMemory<string | null>('sidebar', 'collections');
  return sections(stored, sidebar);
}

export function openSection(id: string): void {
  const now = current();
  if (now.at(-1) !== id) remember(OPEN_SECTIONS, [...now.filter((other) => other !== id), id]);
}

/** The user is working in this section: the Items tab is shown and this is the most recently used. */
export const isInUse = (id: string): boolean =>
  isSection(recall<string | null>('sidebar', 'collections')) && current().at(-1) === id;

export function closeSection(id: string): void {
  remember(
    OPEN_SECTIONS,
    current().filter((other) => other !== id),
  );
}
