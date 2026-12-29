import type { LocalValue } from '@/engine/api';
import { call } from '@/engine/client';

/** Sets this machine's own value for another name in the same holder. The old name keeps its value. */
export async function copyValue(scope: string, old: LocalValue, name: string): Promise<void> {
  const value = old.secret ? await call('variables.reveal', { scope, name: old.name }) : old.value;
  if (value !== null) await call('variables.set', { scope, name, value, secret: old.secret });
}
