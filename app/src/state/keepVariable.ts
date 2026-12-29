import type { SetValue } from '@/engine/api';
import { keepValue } from './docs';
import { setTrial } from './trials';

/** Declares a variable somewhere. The trial value of that name then stops working, so drop it. */
export async function declareVariable(value: SetValue): Promise<void> {
  await keepValue(value);
  setTrial(value.name, null);
}
