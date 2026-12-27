import type { LeftVariables } from '@/engine/api';
import { t } from '@/i18n';

export const variableNames = (left: LeftVariables[]): string =>
  left.map(({ name, variables }) => `${variables.join(', ')} (${name})`).join('; ');

/** Những gì không theo được sang chỗ mới, để người dùng biết phải làm tiếp gì. */
export function leftBehind(
  secrets: LeftVariables[],
  detached = 0,
  kept: string[] = [],
): string | undefined {
  const lines = [
    secrets.length > 0 &&
      t('Giá trị bí mật không đi theo, hãy nhập lại: {names}.', { names: variableNames(secrets) }),
    detached > 0 &&
      t('{count} request ở lại từng theo bản vừa chuyển nay đã tách riêng, nội dung còn nguyên.', {
        count: detached,
      }),
    kept.length > 0 &&
      t(
        'Nơi nhận đã có {names} với nội dung khác nên giữ bản ở đó, hãy kiểm lại những mục dùng chúng.',
        { names: kept.join(', ') },
      ),
  ].filter(Boolean);
  return lines.length ? lines.join(' ') : undefined;
}
