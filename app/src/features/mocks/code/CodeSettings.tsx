import { FileCode2 } from 'lucide-react';
import type { MockDoc } from '@/engine/api';
import { t } from '@/i18n';
import { nameOf, nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { TextField } from '@/ui/TextField';
import { Switch } from '@/ui/Toggle';
import styles from '../editor/Settings.module.css';
import { toCode } from '../toCode';

/** Phần ruột bỏ qua chữ nó không hiểu và lấy mức sẵn có, nên phải nói ngay ở đây. */
const isSize = (text: string | null | undefined) =>
  !text || /^\s*(unlimited|\d+\s*(b|kb|mb|gb)?)\s*$/i.test(text);

/** Nguồn gọi theo tên. Trong workspace nó được ghi bằng ID, thứ không đáng hiện ra. */
function sourceName({ kind, ref }: NonNullable<MockDoc['from']>): string | null {
  if (!ref) return null;
  const node = nodeOf(ref);
  if (node) return nameOf(node);
  const inWorkspace = kind === 'collection' || kind === 'dataset';
  // Không còn trong cây mà cũng không phải đường dẫn file.
  if (inWorkspace && !/[./\\]/.test(ref)) return t('một phần tử đã xóa');
  return ref.split('\n').join(', ');
}

export function CodeSettings({
  doc,
  change,
}: {
  doc: MockDoc;
  change: (some: Partial<MockDoc>) => void;
}) {
  const from = doc.from;
  const source = from ? sourceName(from) : null;
  return (
    <>
      <h3 className={styles.title}>{t('Code')}</h3>
      <TextField
        label={t('Body nhận sẵn tối đa')}
        hint={t(
          "Lớn hơn thì req.body trống, code vẫn đọc được bằng req.on('data'). Ví dụ 5mb, unlimited.",
        )}
        mono
        placeholder="5mb"
        error={
          isSize(doc.maxBody) ? null : t('Gõ một số kèm đơn vị như 200kb hay 5mb, hoặc unlimited')
        }
        value={doc.maxBody ?? ''}
        onChange={(maxBody) => change({ maxBody: maxBody.trim() ? maxBody : undefined })}
      />
      <Switch
        label={t('Mỗi phiên gọi giữ state riêng')}
        hint={t('Phiên lấy từ header x-mock-session, không có thì từ cookie mock tự đặt.')}
        checked={doc.sessions ?? false}
        onChange={(sessions) => change({ sessions })}
      />
      {from && source && (
        <Switch
          label={t('Tự cập nhật khi nguồn đổi')}
          hint={t('Sinh từ {source}. Code đã sửa tay thì không bị ghi đè.', { source })}
          checked={from.sync ?? false}
          onChange={(sync) => change({ from: { ...from, sync } })}
        />
      )}
    </>
  );
}

/** Đổi sang code để mock nhớ được dữ liệu hay tính theo lời gọi tới. */
export function ToCode({ id, doc }: { id: string; doc: MockDoc }) {
  if (!doc.collection) return null;
  return (
    <section className={styles.point}>
      <h3 className={styles.title}>{t('Viết thành code')}</h3>
      <p className={styles.hint}>
        {t('Mỗi địa chỉ thành một đoạn JavaScript trả đúng ví dụ, rồi bạn sửa tiếp.')}
      </p>
      <Button icon={FileCode2} onClick={() => void toCode(id)}>
        {t('Chuyển thành code')}
      </Button>
    </section>
  );
}
