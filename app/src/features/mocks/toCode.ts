import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { save } from '@/shell/saving';
import { docOf } from '@/state/docs';
import { openItem } from '@/state/tabs';
import { reloadTree } from '@/state/tree';
import { toast } from '@/ui/toast';
import { showSection } from './state';

/** Đổi một mock trả lời bằng ví dụ thành code, rồi mở code đó. */
export async function toCode(mock: string): Promise<void> {
  // Đổi ngay trong file, nên bản đang sửa dở phải lưu trước.
  if (docOf(mock)?.dirty && (await save(mock)) === null) return;
  const made = await attempt(t('Chưa chuyển được thành code'), () => call('mock.toCode', { mock }));
  if (!made) return;
  await reloadTree();
  for (const warning of made.warnings) toast(warning, { kind: 'warn', timeout: 8_000 });
  showSection(mock, 'code');
  openItem(mock);
}
