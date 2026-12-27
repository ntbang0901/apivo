import type { PreviewHeader } from '@/engine/api';
import { editCommon, useCommon } from '@/features/parts/common';
import { HeadersEditor } from '@/features/parts/HeadersEditor';
import { ReadRow, ReadTable } from '@/features/parts/ReadTable';
import { t } from '@/i18n';
import { editDoc, useDoc, useDocs } from '@/state/docs';
import {
  inheritedHeaders,
  inheritedSetting,
  useAppSend,
  useLevels,
  useParent,
} from '@/state/inherited';
import { usePreview } from '@/state/preview';
import { useVariables } from '@/state/variables';
import styles from './sections.module.css';

export function HeadersSection({ id }: { id: string }) {
  const doc = useCommon(id);
  // Phần xem trước header app tự thêm chỉ có với request HTTP.
  const isRequest = useDocs(({ docs }) => docs[id]?.doc.kind === 'request');
  const variables = useVariables(useParent(id));
  const levels = useLevels(id);
  if (!doc) return null;
  return (
    <div className={styles.page}>
      <HeadersEditor
        rows={doc.headers}
        onChange={(headers) => editCommon(id, { headers })}
        variables={variables}
        inherited={inheritedHeaders(levels, doc.headers)}
      />
      {isRequest && <AutomaticHeaders id={id} />}
    </div>
  );
}

const WHY: Record<string, () => string> = {
  host: () => t('Tên máy chủ trong URL'),
  'content-length': () => t('Số byte của body'),
  'content-type': () => t('Theo kiểu body'),
  'user-agent': () => t('Tên của app này'),
  accept: () => t('Nhận mọi loại nội dung'),
  'accept-encoding': () => t('Các kiểu nén mà app giải được'),
  connection: () => t('Giữ kết nối để gửi lần sau nhanh hơn'),
  'cache-control': () => t('Bật trong Cài đặt'),
  cookie: () => t('Từ kho cookie'),
  authorization: () => t('Từ mục Xác thực'),
};

/** Những header app tự thêm khi gửi. Tắt được từng cái. */
function AutomaticHeaders({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const levels = useLevels(id);
  const app = useAppSend();
  const preview = usePreview(id);
  if (!doc || !preview) return null;
  const own = doc.settings.hiddenHeaders;
  const hidden = own.length
    ? own
    : (inheritedSetting(levels, app, 'hiddenHeaders').value as string[]);
  const toggle = (name: string, on: boolean) => {
    const key = name.toLowerCase();
    const hiddenHeaders = on ? hidden.filter((one) => one !== key) : [...hidden, key];
    editDoc<'request'>(id, { settings: { ...doc.settings, hiddenHeaders } });
  };
  const given = new Set(
    inheritedHeaders(levels, doc.headers).map(({ value }) => value.name.trim().toLowerCase()),
  );
  const sent = preview.headers.filter(({ auto, name }) => auto && !given.has(name.toLowerCase()));
  const replacing = new Set(sent.filter(({ replaces }) => replaces).map(({ name }) => name));
  const off = hidden.filter((name) => !sent.some((one) => one.name.toLowerCase() === name));
  if (!sent.length && !off.length) return null;
  const row = (
    { name, value, secret }: Pick<PreviewHeader, 'name' | 'value' | 'secret'>,
    on: boolean,
  ) => (
    <ReadRow
      key={name}
      name={name}
      value={value}
      secret={secret}
      dim={!on}
      note={
        replacing.has(name) ? t('Đi thay cho dòng bạn gõ ở bảng trên') : WHY[name.toLowerCase()]?.()
      }
      toggle={{
        checked: on,
        label: on ? t('Tắt {name}', { name }) : t('Bật {name}', { name }),
        onChange: (next) => toggle(name, next),
      }}
    />
  );
  return (
    <ReadTable title={t('App tự thêm khi gửi')}>
      {sent.map((header) => row(header, true))}
      {off.map((name) => row({ name, value: '', secret: false }, false))}
    </ReadTable>
  );
}
