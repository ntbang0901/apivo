import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { save } from '@/shell/saving';
import { docOf } from '@/state/docs';
import { openItem } from '@/state/tabs';
import { reloadTree } from '@/state/tree';
import { toast } from '@/ui/toast';
import { showSection } from './state';

/** Turns a mock answering with examples into code, then opens the code. */
export async function toCode(mock: string): Promise<void> {
  // Changes the file directly, so unsaved edits must be saved first.
  if (docOf(mock)?.dirty && (await save(mock)) === null) return;
  const made = await attempt(t("Couldn't convert to code"), () => call('mock.toCode', { mock }));
  if (!made) return;
  await reloadTree();
  for (const warning of made.warnings) toast(warning, { kind: 'warn', timeout: 8_000 });
  showSection(mock, 'code');
  openItem(mock);
}
