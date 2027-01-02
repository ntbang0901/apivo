import { createElement } from 'react';
import type { SpecChange } from '@/engine/api';
import { call } from '@/engine/client';
import { saveFirst } from '@/features/parts/saveFirst';
import { t } from '@/i18n';
import { openDialog } from '@/ui/dialogs';
import { CompareDialog } from './CompareDialog';
import type { Choices } from './choices';
import { LinkDialog } from './LinkDialog';

/** Where a comparison was left to ask an agent. */
export interface Left {
  picked: SpecChange;
  choices: Choices;
}

/** Empty when nothing is linked, `null` when that cannot be told. */
async function linkedSource(collection: string): Promise<string | null> {
  const state = await call('spec.state', { collection }).catch(() => null);
  return state ? state.source : null;
}

let isOpening = false;

/** `source` is a file or address the user just chose; without it the linked one is read. */
export async function openCompare(collection: string, source?: string, left?: Left): Promise<void> {
  // The second click of a double click comes before there is a dialog to catch it.
  if (isOpening) return;
  isOpening = true;
  const linked = source ?? (await linkedSource(collection));
  isOpening = false;
  if (linked === '') return openLink(collection);
  if (!(await saveFirst([collection], t('The comparison reads the saved requests.')))) return;
  await openDialog((close) =>
    createElement(CompareDialog, {
      collection,
      source,
      from: linked ?? '',
      left,
      close: () => close(),
    }),
  );
}

export async function openLink(collection: string, given?: string): Promise<void> {
  const current = given ?? (await linkedSource(collection)) ?? '';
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
