import { t } from '@/i18n';
import { toastError } from '@/ui/toast';
import { docOf, isTypedElsewhere, type OpenDoc, saveDoc, useDocs } from './docs';
import { writeLater } from './later';
import { undecidedParts } from './linked';
import { useSettings } from './settings';

/** Saves after this long without typing. */
const DELAY = 1000;

/**
 * A request with no place in the tree, a file just changed outside, or a pending question about editing the
 * original or separately, is left to the user.
 */
const canSave = (open: OpenDoc) =>
  open.dirty && open.saved !== null && open.outside === null && !undecidedParts(open).length;

/** Other requests take variables from these, so a send must not leave before they are saved. */
const HOLDS_VARIABLES = new Set(['environment', 'globals', 'collection', 'folder']);

async function save(id: string): Promise<void> {
  const open = docOf(id);
  if (!open || !canSave(open) || !useSettings.getState().autoSave) return;
  try {
    await saveDoc(id);
  } catch (error) {
    toastError(t("Couldn't save automatically"), error);
    throw error;
  }
}

function schedule(open: OpenDoc): void {
  if (!canSave(open)) return;
  const isSent = HOLDS_VARIABLES.has(open.doc.kind);
  writeLater(`save ${open.id}`, DELAY, () => save(open.id), { isSent });
}

/** Saves for the user when settings allow. Returns the stop function. */
export function startAutosave(): () => void {
  const stopDocs = useDocs.subscribe(({ docs }, before) => {
    if (!useSettings.getState().autoSave) return;
    for (const open of Object.values(docs)) {
      const changed = open.doc !== before.docs[open.id]?.doc;
      if (changed && !isTypedElsewhere(open.id)) schedule(open);
    }
  });
  const stopSettings = useSettings.subscribe(({ autoSave }, before) => {
    if (autoSave && !before.autoSave) Object.values(useDocs.getState().docs).forEach(schedule);
  });
  return () => {
    stopDocs();
    stopSettings();
  };
}
