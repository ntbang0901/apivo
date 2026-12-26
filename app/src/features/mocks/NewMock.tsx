import { useState } from 'react';
import type { MakeFrom, MockTemplate } from '@/engine/api';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { useTree } from '@/state/tree';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { namedOr } from '@/ui/ItemName';
import { Select } from '@/ui/Select';
import { Field, NumberField, TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { makeMock } from './make';
import styles from './NewMock.module.css';

export type Source = 'collection' | 'spec' | 'json' | 'template';

export async function newMock(source?: Source): Promise<void> {
  await openDialog((close) => <NewMock start={source} close={close} />);
}

const TEMPLATES: { value: MockTemplate; label: () => string }[] = [
  { value: 'users', label: () => t('Người dùng') },
  { value: 'products', label: () => t('Sản phẩm') },
  { value: 'orders', label: () => t('Đơn hàng') },
  { value: 'posts', label: () => t('Bài viết') },
];

function NewMock({ start, close }: { start: Source | undefined; close: () => void }) {
  const { collections, nodes } = useTree();
  // Chưa có collection nào thì mở sẵn cách dựng dùng được ngay.
  const [source, setSource] = useState<Source>(
    start ?? (collections.length ? 'collection' : 'template'),
  );
  const [collection, setCollection] = useState(collections[0] ?? '');
  const [spec, setSpec] = useState('');
  const [method, setMethod] = useState('GET');
  const [path, setPath] = useState('');
  const [status, setStatus] = useState<number | null>(200);
  const [body, setBody] = useState('{\n  "ten": "{{$randomFullName}}"\n}');
  const [template, setTemplate] = useState<MockTemplate>('users');
  const [busy, setBusy] = useState(false);

  const from = (): MakeFrom | null => {
    if (source === 'collection') return collection ? { type: 'collection', id: collection } : null;
    if (source === 'template') return { type: 'template', template };
    if (source === 'json') {
      if (!path.trim() || status === null) return null;
      return { type: 'json', method, path, status, body };
    }
    // Phần ruột tự nhận ra đây là link, đường dẫn hay nội dung tài liệu.
    return spec.trim() ? { type: 'spec', source: { type: 'text', text: spec } } : null;
  };
  const submit = async () => {
    const chosen = from();
    if (!chosen) return;
    setBusy(true);
    const made = await makeMock(chosen);
    // Chưa dựng được thì hộp ở lại, để sửa mà không phải gõ lại.
    if (made) close();
    else setBusy(false);
  };
  const pickFile = async () => {
    const [file] = await platform.pickFiles({ title: t('Chọn file tài liệu API') });
    if (file) setSpec(file);
  };
  return (
    <Dialog
      title={t('Mock mới')}
      onClose={close}
      onSubmit={() => void submit()}
      submitLabel={t('Dựng và chạy')}
      submitDisabled={from() === null}
      busy={busy}
      size="md"
    >
      <Segmented
        label={t('Dựng từ')}
        value={source}
        options={[
          { value: 'collection', label: t('Collection') },
          { value: 'spec', label: t('Tài liệu API') },
          { value: 'json', label: t('Dán JSON') },
          { value: 'template', label: t('Mẫu') },
        ]}
        onChange={setSource}
      />
      <div className={styles.form}>
        {source === 'collection' &&
          (collections.length ? (
            <Field id="mock-collection" label={t('Collection có ví dụ')}>
              <Select
                id="mock-collection"
                label={t('Collection có ví dụ')}
                value={collection}
                options={collections.map((id) => ({ value: id, label: namedOr(nodes[id]?.name) }))}
                onChange={setCollection}
              />
            </Field>
          ) : (
            <p className={styles.hint}>
              {t('Workspace chưa có collection nào. Chọn cách khác ở trên.')}
            </p>
          ))}
        {source === 'spec' && (
          <>
            <label className={styles.label} htmlFor="mock-spec">
              {t('Đường dẫn file, link, hoặc nội dung OpenAPI, Swagger, RAML')}
            </label>
            <textarea
              id="mock-spec"
              data-first-focus
              className={`${styles.area} mono`}
              rows={8}
              spellCheck={false}
              value={spec}
              onChange={(event) => setSpec(event.target.value)}
            />
            <Button size="sm" onClick={() => void pickFile()}>
              {t('Chọn file…')}
            </Button>
          </>
        )}
        {source === 'json' && (
          <>
            <div className={styles.line}>
              <Select
                label={t('Method')}
                value={method}
                options={['GET', 'POST', 'PUT', 'PATCH', 'DELETE'].map((value) => ({
                  value,
                  label: value,
                }))}
                onChange={setMethod}
              />
              <TextField
                label={t('Đường dẫn')}
                showLabel={false}
                data-first-focus
                mono
                placeholder="/users/:id"
                value={path}
                onChange={setPath}
              />
              <NumberField
                label={t('Status')}
                value={status}
                min={200}
                max={599}
                onChange={setStatus}
              />
            </div>
            <label className={styles.label} htmlFor="mock-json">
              {t('JSON trả về')}
            </label>
            <textarea
              id="mock-json"
              className={`${styles.area} mono`}
              rows={8}
              spellCheck={false}
              value={body}
              onChange={(event) => setBody(event.target.value)}
            />
          </>
        )}
        {source === 'template' && (
          <>
            <Field id="mock-template" label={t('Bộ mẫu')}>
              <Select
                id="mock-template"
                label={t('Bộ mẫu')}
                value={template}
                options={TEMPLATES.map(({ value, label }) => ({ value, label: label() }))}
                onChange={setTemplate}
              />
            </Field>
            <p className={styles.hint}>
              {t('Năm địa chỉ liệt kê, xem, tạo, sửa và xóa, với dữ liệu giả đổi mỗi lần gọi.')}
            </p>
          </>
        )}
        {source !== 'collection' && (
          <p className={styles.hint}>
            {t('Một collection mới được tạo để giữ các ví dụ, sửa ở đó là mock đổi theo.')}
          </p>
        )}
      </div>
    </Dialog>
  );
}
