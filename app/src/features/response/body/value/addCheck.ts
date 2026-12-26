import type { Path } from '@/features/parts/jsonPath';
import { t } from '@/i18n';
import { docOf, editDoc, openDoc } from '@/state/docs';
import { requestOf } from '@/state/send';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { toast } from '@/ui/toast';
import { append, checkFor } from './check';

/** Thêm một bước kiểm tra vào script sau response của request. */
export async function addCheck(key: string, path: Path, raw: string): Promise<void> {
  const id = requestOf(key);
  if (id !== key) {
    // Response này hiện ở ngoài khung soạn, nên mở request ra để thấy script vừa được thêm gì.
    if (!nodeOf(id)) return;
    openItem(id);
    await openDoc(id);
  }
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
