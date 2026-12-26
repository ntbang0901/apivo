import type { Path } from '@/features/parts/jsonPath';
import { t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { toast } from '@/ui/toast';
import { append, checkFor } from './check';

/** Thêm một bước kiểm tra vào script sau response của request. */
export function addCheck(id: string, path: Path, raw: string): void {
  if (docOf(id)?.doc.kind !== 'request') return;
  const { code, onlyKind } = checkFor(path, raw);
  const change = (next: (script: string) => string) =>
    editDoc<'request'>(id, ({ scripts }) => ({
      scripts: { ...scripts, afterResponse: next(scripts.afterResponse) },
    }));
  change((script) => append(script, code));
  toast(t('Đã thêm bước kiểm tra vào script sau khi nhận'), {
    kind: 'ok',
    description: onlyKind
      ? t('Chỉ kiểm tra kiểu dữ liệu, vì giá trị quá dài hoặc trông như bí mật.')
      : undefined,
    action: {
      label: t('Hoàn tác'),
      // Người dùng có thể đã sửa script tiếp, nên chỉ bỏ đúng đoạn vừa thêm.
      run: () => change((script) => script.replace(code, () => '').trimEnd()),
    },
  });
}
