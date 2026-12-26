import type { Doc, Kind } from '@/engine/api';
import { docOf, openDoc } from '@/state/docs';
import { revealIn, type TextSpot } from '@/state/reveal';
import { showSection } from '@/state/sections';
import { useSettings } from '@/state/settings';
import { openItem } from '@/state/tabs';
import { contributions } from './registry';

/** Luôn hiện ở đầu khung soạn, không nằm trong mục nào. */
const ALWAYS_SHOWN = ['name', 'url'];

function sectionOf(kind: Kind, pointer: string): string | null {
  const [, part = ''] = pointer.split('/');
  const sections = contributions(kind === 'request' ? 'requestSections' : 'groupSections');
  const found = sections.find(
    ({ holds, accepts }) => holds?.includes(part) && (accepts?.(kind) ?? true),
  );
  return found?.id ?? null;
}

/** Khung soạn có chỗ sửa đoạn chữ này. */
export function hasPlace(kind: Kind, pointer: string): boolean {
  const [, part = ''] = pointer.split('/');
  return kind === 'environment' || ALWAYS_SHOWN.includes(part) || sectionOf(kind, pointer) !== null;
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
  openItem(id, { preview: useSettings.getState().previewTabs });
  await openDoc(id);
  const doc = docOf(id)?.doc;
  // Không đọc được file thì tab đang hiện lý do.
  if (!doc) return;
  const { kind } = doc;
  const spot = typeof where === 'function' ? where(doc) : where;
  const section = sectionOf(kind, spot.pointer);
  if (section) showSection(kind === 'request' ? 'request' : 'group', id, section);
  revealIn(doc, { id, focus, ...spot });
}
