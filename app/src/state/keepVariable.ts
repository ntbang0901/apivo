import type { SetValue } from '@/engine/api';
import { keepValue } from './docs';
import { setTrial } from './trials';

/** Khai báo biến ở một nơi. Từ đó giá trị thử cùng tên hết tác dụng nên bỏ luôn. */
export async function declareVariable(value: SetValue): Promise<void> {
  await keepValue(value);
  setTrial(value.name, null);
}
