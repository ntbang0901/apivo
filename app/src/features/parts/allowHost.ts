import type { BarredView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { withVault } from '@/state/vault';
import { attempt } from './items';

/** Cho mục trong két được gửi tới máy vừa bị chặn. `false` khi chưa đổi được gì. */
export async function allowHost({ name, host }: BarredView): Promise<boolean> {
  const done = await attempt(t('Chưa đổi được danh sách máy'), () =>
    withVault(async () => {
      await call('vault.allow', { name, host });
      return true;
    }),
  );
  return done === true;
}
