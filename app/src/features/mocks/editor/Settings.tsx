import { FileCode2, Server } from 'lucide-react';
import { useId, useState } from 'react';
import type { MockDoc, MockMatch } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { editDoc, useDocs } from '@/state/docs';
import { nameOf, nodeOf, reloadTree, useTree } from '@/state/tree';
import { activeEnvironment, chooseEnvironment } from '@/state/variables';
import { Button } from '@/ui/Button';
import { Select } from '@/ui/Select';
import { Field, NumberField, TextField } from '@/ui/TextField';
import { Switch } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { toCode } from '../toCode';
import { useVersion } from '../useVersion';
import styles from './Settings.module.css';

const named = (id: string) => {
  const node = nodeOf(id);
  return node ? nameOf(node) : t('Đã bị xóa');
};

export function Settings({ id, doc }: { id: string; doc: MockDoc }) {
  const { collections, environments } = useTree();
  const own = useId();
  const change = (some: Partial<MockDoc>) => editDoc<'mock'>(id, some);
  const match = (some: Partial<MockMatch>) => change({ match: { ...doc.match, ...some } });
  const isCode = doc.answers === 'code';
  const collectionLabel = isCode
    ? t('Collection cho pm.mock và tên lời gọi')
    : t('Trả lời bằng ví dụ của');
  return (
    <div className={styles.form}>
      <Field id={`${own}-source`} label={collectionLabel}>
        <Select
          id={`${own}-source`}
          label={collectionLabel}
          value={doc.collection ?? ''}
          options={[
            ...(isCode ? [{ value: '', label: t('Không dùng collection nào') }] : []),
            ...collections.map((one) => ({ value: one, label: named(one) })),
            ...(doc.collection && !nodeOf(doc.collection)
              ? [{ value: doc.collection, label: t('Collection đã bị xóa') }]
              : []),
          ]}
          onChange={(collection) => change({ collection: collection || null })}
        />
      </Field>
      <Field id={`${own}-environment`} label={t('Lấy giá trị biến từ môi trường')}>
        <Select
          id={`${own}-environment`}
          label={t('Lấy giá trị biến từ môi trường')}
          value={doc.environment ?? ''}
          options={[
            { value: '', label: t('Không dùng môi trường nào') },
            ...environments.map((one) => ({ value: one, label: named(one) })),
          ]}
          onChange={(environment) => change({ environment: environment || null })}
        />
      </Field>
      <NumberField
        label={t('Cổng')}
        hint={t('Đổi cổng có tác dụng ở lần chạy sau.')}
        value={doc.port}
        min={1}
        max={65_535}
        onChange={(port) => port && change({ port })}
      />
      <Switch
        label={t('Cho trang web gọi (CORS)')}
        hint={t('Trình duyệt ở địa chỉ khác đọc được câu trả lời.')}
        checked={doc.cors}
        onChange={(cors) => change({ cors })}
      />
      {isCode ? (
        <CodeSettings doc={doc} change={change} />
      ) : (
        <>
          <h3 className={styles.title}>{t('Chọn ví dụ')}</h3>
          <Switch
            label={t('So cả body')}
            hint={t('Chỉ trả ví dụ có body request giống hệt.')}
            checked={doc.match.body}
            onChange={(body) => match({ body })}
          />
          <HeaderNames headers={doc.match.headers} onChange={(headers) => match({ headers })} />
          <Switch
            label={t('Chấp nhận đường dẫn gõ sai chút ít')}
            hint={t('Tắt thì đường dẫn phải đúng từng đoạn, dễ biết mình gọi sai.')}
            checked={doc.match.loose}
            onChange={(loose) => match({ loose })}
          />
          <ToCode id={id} doc={doc} />
        </>
      )}
      <Point id={id} doc={doc} />
    </div>
  );
}

function CodeSettings({ doc, change }: { doc: MockDoc; change: (some: Partial<MockDoc>) => void }) {
  const from = doc.from;
  const source = !from
    ? null
    : from.kind === 'collection' && from.ref && nodeOf(from.ref)
      ? named(from.ref)
      : from.ref?.split('\n').join(', ');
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
function ToCode({ id, doc }: { id: string; doc: MockDoc }) {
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

/** Ô giữ nguyên chữ đang gõ, vì dấu phẩy ở cuối chưa thành tên header nào. */
function HeaderNames({
  headers,
  onChange,
}: {
  headers: string[];
  onChange: (h: string[]) => void;
}) {
  const [typed, setTyped] = useState<string | null>(null);
  return (
    <TextField
      label={t('So cả các header này')}
      hint={t('Tên header, cách nhau bằng dấu phẩy.')}
      mono
      value={typed ?? headers.join(', ')}
      onBlur={() => setTyped(null)}
      onChange={(text) => {
        setTyped(text);
        onChange(
          text
            .split(',')
            .map((name) => name.trim())
            .filter(Boolean),
        );
      }}
    />
  );
}

/** Để request của collection gọi vào mock mà địa chỉ thật còn nguyên. */
function Point({ id, doc }: { id: string; doc: MockDoc }) {
  const [wanted, choose] = useState('');
  const revision = useDocs(({ docs }) => docs[id]?.saved?.revision ?? '');
  const version = useVersion('itemsChanged');
  const { value: found } = useRefreshed(`${id} ${revision} ${version}`, () =>
    call('mock.addresses', { mock: id }),
  );
  const variables = found ?? [];
  const variable = wanted || variables[0]?.name || '';
  const target = doc.address;
  const point = async () => {
    const base = activeEnvironment() ?? undefined;
    const made = await attempt(t('Chưa tạo được môi trường'), () =>
      call('mock.point', { mock: id, variable, ...(base ? { base } : {}) }),
    );
    if (!made) return;
    await reloadTree();
    chooseEnvironment(made.environment);
    toast(t('Đang dùng môi trường "{name}"', { name: made.name }), {
      kind: 'ok',
      description: t('Request dùng {variable} giờ gọi vào mock.', { variable }),
    });
  };
  return (
    <section className={styles.point}>
      <h3 className={styles.title}>{t('Môi trường trỏ vào mock')}</h3>
      <p className={styles.hint}>
        {t('Tạo một môi trường riêng có địa chỉ là mock. Môi trường đang dùng giữ nguyên giá trị.')}
      </p>
      {target && nodeOf(target.environment) && (
        <p className={styles.current}>
          <span>
            {t('Đã có "{name}", biến {variable}', {
              name: named(target.environment),
              variable: target.name,
            })}
          </span>
          <Button size="sm" onClick={() => chooseEnvironment(target.environment)}>
            {t('Dùng môi trường này')}
          </Button>
        </p>
      )}
      {variables.length ? (
        <div className={styles.line}>
          <Select
            label={t('Biến địa chỉ')}
            value={variable}
            options={variables.map((one) => ({
              value: one.name,
              label: t('{name} ({count} request)', { name: one.name, count: one.count }),
            }))}
            onChange={choose}
          />
          <Button icon={Server} onClick={() => void point()}>
            {t('Tạo môi trường trỏ vào mock')}
          </Button>
        </div>
      ) : (
        <p className={styles.hint}>
          {t('Request của collection chưa dùng biến nào làm địa chỉ, ví dụ {example}.', {
            example: '{{baseUrl}}',
          })}
        </p>
      )}
    </section>
  );
}
