import type { FocusedText } from '@/editor/focused';
import { readsVariable } from '@/editor/scriptValue';
import { putBack } from '@/editor/textActions';
import { vaultPlace, vaultVariable } from '@/state/vault';
import { tellKept } from '../parts/keepInVault';
import { addItem } from './ItemDialog';

/** Cất chữ đang chọn vào két, rồi đặt chỗ lấy nó ra vào đúng chỗ đó. */
export async function keepSelected(field: FocusedText): Promise<void> {
  const value = field.selected();
  if (!value) return;
  const name = await addItem({ value, name: field.hint() });
  if (!name) return;
  const isUsed = putBack(field, value, vaultVariable(name));
  if (!isUsed)
    tellKept(name, isUsed === false ? readsVariable(vaultVariable(name)) : vaultPlace(name));
}
