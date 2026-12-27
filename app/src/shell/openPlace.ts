import type { Doc, Kind } from '@/engine/api';
import { docOf, openDoc } from '@/state/docs';
import { revealIn, type TextSpot } from '@/state/reveal';
import { showSection } from '@/state/sections';
import { useSettings } from '@/state/settings';
import { openItem } from '@/state/tabs';
import { isItem, nodeOf } from '@/state/tree';
import { contributions, itemKindOf, sectionsFor } from './registry';

/** Luôn hiện ở đầu khung soạn, không nằm trong mục nào. */
const ALWAYS_SHOWN = ['name', 'url'];

function sectionsOf(kind: Kind) {
  // Loại chưa soạn được thì chưa mục nào sửa được nó.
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

/** Khung soạn có chỗ sửa đoạn chữ này. */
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
 * Mở phần tử ở đúng mục, đúng ô, và bôi chọn đoạn chữ. Phải đọc nội dung mới biết là đoạn nào thì
 * `where` là hàm.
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
  // Không đọc được file thì tab đang hiện lý do.
  if (!doc) return;
  const spot = typeof where === 'function' ? where(doc) : where;
  const section = sectionOf(doc.kind, spot.pointer);
  if (section) showSection(isItem(doc.kind) ? doc.kind : 'group', id, section);
  revealIn(doc, { id, focus, ...spot });
}
