import { FieldTable, type RowFlaws } from '@/editor/FieldTable';
import type { Field } from '@/engine/api';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { useParent } from '@/state/inherited';
import { useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import styles from './Sections.module.css';

/** Metadata gửi kèm lời gọi. Tên được viết thường vì HTTP/2 chỉ nhận chữ thường. */
export function MetadataSection({ id }: { id: string }) {
  const doc = useDoc<'grpc'>(id);
  const variables = useVariables(useParent(id));
  if (!doc) return null;
  const change = (metadata: Field[]) =>
    editDoc<'grpc'>(id, {
      metadata: metadata.map((row) => ({ ...row, name: row.name.toLowerCase() })),
    });
  const unencoded = doc.metadata.flatMap((row, index) =>
    row.enabled && isBinary(row.name) && !isBase64(row.value ?? '') ? [{ row, index }] : [],
  );
  return (
    <div className={styles.page}>
      <FieldTable
        label={t('Metadata')}
        place="/metadata"
        rows={doc.metadata}
        onChange={change}
        variables={variables}
        flawsOf={flawsOf}
      />
      {unencoded.map(({ row, index }) => (
        <p key={index} className={styles.note}>
          {t('{name} mang dữ liệu nhị phân nên giá trị phải là base64.', { name: row.name })}
          <Button
            size="sm"
            onClick={() =>
              change(
                doc.metadata.map((one, at) =>
                  at === index ? { ...one, value: toBase64(one.value ?? '') } : one,
                ),
              )
            }
          >
            {t('Đổi chữ này sang base64')}
          </Button>
        </p>
      ))}
      <p className={styles.note}>
        {t('Tên tận cùng bằng -bin mang dữ liệu nhị phân, giá trị viết bằng base64.')}
      </p>
    </div>
  );
}

/** Những tên mà phần ruột tự đặt, nên dòng mang tên đó không được gửi. */
const RESERVED =
  /^(:.*|grpc-.*|content-type|te|host|connection|keep-alive|transfer-encoding|upgrade|proxy-connection)$/;

const isBinary = (name: string) => name.endsWith('-bin');

const isBase64 = (value: string) =>
  value.includes('{{') || /^[A-Za-z0-9+/_-]*={0,2}$/.test(value.trim());

const toBase64 = (text: string) => btoa(String.fromCharCode(...new TextEncoder().encode(text)));

function flawsOf({ name, value: given }: Field): RowFlaws {
  const value = given ?? '';
  const mark = (text: string, of: string) => ({ from: 0, to: of.length, text, fixed: null });
  return {
    name: RESERVED.test(name.trim())
      ? mark(t('Tên này do gRPC đặt, dòng này không được gửi.'), name)
      : null,
    value:
      !isBinary(name) && !value.includes('{{') && /[^\x20-\x7e]/.test(value)
        ? mark(t('Metadata chỉ nhận chữ không dấu. Dữ liệu khác thì đặt tên tận cùng -bin.'), value)
        : null,
  };
}
