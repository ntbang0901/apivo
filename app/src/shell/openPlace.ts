import type { Doc, Kind } from '@/engine/api';
import { docOf, openDoc } from '@/state/docs';
import { revealIn, type TextSpot } from '@/state/reveal';
import { showSection } from '@/state/sections';
import { useSettings } from '@/state/settings';
import { openItem } from '@/state/tabs';
import { isItem, nodeOf } from '@/state/tree';
import { contributions, itemKindOf, sectionsFor } from './registry';

/** Always shown at the top of the editor, inside no section. */
const ALWAYS_SHOWN = ['name', 'url'];

function sectionsOf(kind: Kind) {
  // A kind that cannot be edited yet has no section that can edit it.
  if (isItem(kind)) {
    return kind === 'request' || itemKindOf(kind) ? sectionsFor('requestSections', kind) : [];
  }
  return contributions('groupSections').filter(({ accepts }) => accepts?.(kind) ?? true);
}

function sectionOf(kind: Kind, pointer: string): string | null {
  const [, part = ''] = pointer.split('/');
  return sectionsOf(kind).find(({ holds }) => holds?.includes(part))?.id ?? null;
}

const partEditorOf = (kind: Kind, pointer: string) =>
  contributions('partEditors').find(({ holds }) => holds(kind, pointer));

/** The editor has a place to edit this stretch. */
export function hasPlace(kind: Kind, pointer: string): boolean {
  const [, part = ''] = pointer.split('/');
  return (
    kind === 'environment' ||
    kind === 'mock' ||
    ALWAYS_SHOWN.includes(part) ||
    partEditorOf(kind, pointer) !== undefined ||
    sectionOf(kind, pointer) !== null
  );
}

/**
 * Opens the item at the right section and field and selects the text. When the content has to be read to know
 * which stretch, `where` is a function.
 */
export async function openPlace(
  id: string,
  where: TextSpot | ((doc: Doc) => TextSpot),
  focus = true,
): Promise<void> {
  const options = { preview: useSettings.getState().previewTabs };
  const kind = nodeOf(id)?.kind;
  const editor = typeof where === 'object' && kind ? partEditorOf(kind, where.pointer) : undefined;
  if (editor && typeof where === 'object') {
    await openDoc(id);
    const doc = docOf(id)?.doc;
    const target = doc && editor.open(id, where.pointer, options);
    if (target) return revealIn(doc, { focus, ...where, id: target });
  }
  openItem(id, options);
  await openDoc(id);
  const doc = docOf(id)?.doc;
  // If the file cannot be read the tab shows why.
  if (!doc) return;
  const spot = typeof where === 'function' ? where(doc) : where;
  const section = sectionOf(doc.kind, spot.pointer);
  if (section) showSection(isItem(doc.kind) ? doc.kind : 'group', id, section);
  revealIn(doc, { id, focus, ...spot });
}
