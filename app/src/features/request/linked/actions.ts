import type { LinkPart } from '@/engine/api';
import { attempt } from '@/features/parts/items';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { docOf } from '@/state/docs';
import { editOrigin, followAgain } from '@/state/linked';
import { showSection } from '@/state/sections';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { namedOr } from '@/ui/ItemName';
import { toast } from '@/ui/toast';
import { partName } from './parts';

const originOf = (id: string) => {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'request' ? nodeOf(doc.link?.to) : undefined;
};

/** Carries what was just typed to the original and opens it, for the user to review and save. */
export async function editThere(id: string, parts: LinkPart[], section: string): Promise<void> {
  const origin = originOf(id);
  if (!origin) return;
  const moved = await attempt(t("Couldn't open the original"), () => editOrigin(id, parts));
  if (moved === null) return;
  showSection('request', origin.id, section);
  openItem(origin.id);
  if (moved) return;
  toast(t('“{name}” has other unsaved changes in this part', { name: namedOr(origin.name) }), {
    kind: 'warn',
    description: t(
      'Save the original first, then choose again. What you typed is still in the other request.',
    ),
  });
}

export async function reuse(id: string, part: LinkPart): Promise<void> {
  const undo = await attempt(t("Couldn't read the original"), () => followAgain(id, [part]));
  if (undo) undoable(t('Now using “{part}” from the original', { part: partName(part) }), undo);
}
