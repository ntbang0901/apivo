import type { LocalValue } from '@/engine/api';
import { call } from '@/engine/client';

/** Đặt giá trị riêng của máy này cho một tên khác trong cùng nơi chứa. Tên cũ vẫn giữ giá trị của nó. */
export async function copyValue(scope: string, old: LocalValue, name: string): Promise<void> {
  const value = old.secret ? await call('variables.reveal', { scope, name: old.name }) : old.value;
  if (value !== null) await call('variables.set', { scope, name, value, secret: old.secret });
}
