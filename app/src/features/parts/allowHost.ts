import type { BarredView } from '@/engine/api';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { withVault } from '@/state/vault';
import { attempt } from './items';

/** Vì sao request do script gửi chưa đi được. */
export const barredWords = ({ name, host }: BarredView): string =>
  t('Script chưa gửi được request tới {host}: “{name}” trong két không được phép tới đó.', {
    name,
    host,
  });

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
