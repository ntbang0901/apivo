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
import { type Answers, CodeChoice } from './make/CodeChoice';
import { CodeSource, type CodeStart, DataSource } from './make/FileSources';
import styles from './NewMock.module.css';

export type Source = 'collection' | 'spec' | 'data' | 'json' | 'template' | 'code';

export async function newMock(source?: Source): Promise<void> {
  await openDialog((close) => <NewMock start={source} close={close} />);
}

/** `cart` sinh thẳng code, không qua collection như các bộ mẫu khác. */
type Template = MockTemplate | 'cart';

const TEMPLATES: { value: Template; label: () => string }[] = [
  { value: 'users', label: () => t('Người dùng') },
  { value: 'products', label: () => t('Sản phẩm') },
  { value: 'orders', label: () => t('Đơn hàng') },
  { value: 'posts', label: () => t('Bài viết') },
  { value: 'cart', label: () => t('Giỏ hàng, viết bằng JavaScript') },
];

function NewMock({ start, close }: { start: Source | undefined; close: () => void }) {
  const { collections, datasets, nodes } = useTree();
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
  const [template, setTemplate] = useState<Template>('users');
  const [paths, setPaths] = useState<string[]>([]);
  const [dataset, setDataset] = useState<string | null>(null);
  const [codeStart, setCodeStart] = useState<CodeStart>('blank');
  const [folder, setFolder] = useState('');
  const [answers, setAnswers] = useState<Answers>('examples');
  const [sync, setSync] = useState(true);
  const [busy, setBusy] = useState(false);
  const canAnswerByCode = source === 'collection' || source === 'spec';

  const from = (): MakeFrom | null => {
    if (source === 'collection') return collection ? { type: 'collection', id: collection } : null;
    if (source === 'template') {
      return template === 'cart' ? { type: 'cart' } : { type: 'template', template };
    }
    if (source === 'data') {
      if (dataset) return { type: 'dataset', id: dataset };
      return paths.length ? { type: 'rows', paths } : null;
    }
    if (source === 'code') {
      if (codeStart === 'blank') return { type: 'blank' };
      return folder.trim() ? { type: 'postman', path: folder.trim() } : null;
    }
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
    const code = canAnswerByCode && answers !== 'examples' ? { mode: answers, sync } : undefined;
    const made = await makeMock(chosen, code ? { code } : {});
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
          { value: 'data', label: t('Dữ liệu') },
          { value: 'json', label: t('Dán JSON') },
          { value: 'template', label: t('Mẫu') },
          { value: 'code', label: t('JavaScript') },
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
        {source === 'data' && (
          <DataSource
            datasets={datasets}
            dataset={dataset}
            paths={paths}
            onDataset={setDataset}
            onPaths={setPaths}
          />
        )}
        {source === 'code' && (
          <CodeSource
            start={codeStart}
            folder={folder}
            onStart={setCodeStart}
            onFolder={setFolder}
          />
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
              {template === 'cart'
                ? t('Thêm vào giỏ, xem giỏ và thanh toán. Code nhớ giỏ giữa các lần gọi.')
                : t('Năm địa chỉ liệt kê, xem, tạo, sửa và xóa, với dữ liệu giả đổi mỗi lần gọi.')}
            </p>
          </>
        )}
        {canAnswerByCode && (source === 'spec' || collections.length > 0) && (
          <CodeChoice
            value={answers}
            sync={sync}
            // Nội dung dán thẳng vào thì không còn chỗ nào để đọc lại.
            canSync={source === 'collection' || !spec.includes('\n')}
            onChange={setAnswers}
            onSync={setSync}
          />
        )}
        {(source === 'json' ||
          (source === 'template' && template !== 'cart') ||
          (source === 'spec' && answers === 'examples')) && (
          <p className={styles.hint}>
            {t('Một collection mới được tạo để giữ các ví dụ, sửa ở đó là mock đổi theo.')}
          </p>
        )}
      </div>
    </Dialog>
  );
}
