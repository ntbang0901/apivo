import { createElement } from 'react';
import { saveFirst } from '@/features/parts/saveFirst';
import { t } from '@/i18n';
import { openDialog } from '@/ui/dialogs';
import { CompareDialog } from './CompareDialog';
import { LinkDialog } from './LinkDialog';

/**
 * `source` is a file or address the user just chose; without it the linked one is read. `at` is the
 * change to show first.
 */
export async function openCompare(collection: string, source?: string, at?: number): Promise<void> {
  if (!(await saveFirst([collection], t('The comparison reads the saved requests.')))) return;
  await openDialog((close) =>
    createElement(CompareDialog, { collection, source, at, close: () => close() }),
  );
}

export async function openLink(collection: string, current = ''): Promise<void> {
  if (!(await saveFirst([collection], t('The comparison reads the saved requests.')))) return;
  const linked = await openDialog<boolean>((close) =>
    createElement(LinkDialog, { collection, current, close }),
  );
  if (linked) await openCompare(collection);
}

/** What a collection remembers about its specification, as far as the screen needs it. */
export interface LinkedSpec {
  source?: string;
  applied?: number;
  hash?: string;
}

export const recordOf = (doc: unknown): LinkedSpec | undefined =>
  (doc as { spec?: LinkedSpec } | undefined)?.spec;
