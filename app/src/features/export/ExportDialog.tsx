import { Copy } from 'lucide-react';
import { useId, useState } from 'react';
import type { ExportPlan, JsonValue, Selection } from '@/engine/api';
import { call } from '@/engine/client';
import { OptionFields } from '@/features/parts/OptionFields';
import { useRefreshed } from '@/features/parts/useLoaded';
import { sentence, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { writeNow } from '@/state/later';
import { nameOf, nodeOf } from '@/state/tree';
import { Button } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { Spinner } from '@/ui/Spinner';
import { Field } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toastError } from '@/ui/toast';
import styles from './ExportDialog.module.css';
import { FORMATS, optionTexts } from './formats';
import { Omissions } from './Omissions';
import type { ExportRequest } from './open';
import { Secrets } from './Secrets';
import { saveExport } from './save';

export function ExportDialog({
  items,
  format: initial = 'postman',
  canWiden = false,
  close,
}: ExportRequest & { close: () => void }) {
  const [format, setFormat] = useState(initial);
  const [isWide, setWide] = useState(false);
  const [options, setOptions] = useState<Record<string, JsonValue>>({});
  const [secrets, setSecrets] = useState(false);
  const [localValues, setLocalValues] = useState(false);
  const [asZip, setAsZip] = useState(true);
  const [isWriting, setWriting] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const formatId = useId();

  const chosen = isWide ? undefined : items;
  const selection: Selection = {
    format,
    options,
    secrets,
    localValues,
    ...(chosen && { items: chosen }),
  };
  const known = useRefreshed(`formats ${attempt}`, () => call('export.formats')).value;
  const formats = known ?? [{ id: format, options: [] }];
  const key = JSON.stringify([selection, attempt]);
  const plan = useRefreshed(key, async () => {
    // Chữ vừa gõ có thể còn đang chờ ghi.
    await writeNow();
    return { key, plan: await call('export.plan', selection) };
  });
  const value = plan.value?.plan;
  // Kế hoạch cũ còn trên màn hình cho khỏi nháy, nhưng tên file và số file của nó không còn đúng.
  const isStale = plan.value?.key !== key;
  const specs = formats.find(({ id }) => id === format)?.options ?? [];
  const isEmpty = value?.files.length === 0;
  const withSecrets = secrets && (value?.secrets.length ?? 0) > 0;
  const isBlocked = Boolean(value?.blocked);

  const submit = async () => {
    if (!value) return;
    setWriting(true);
    try {
      if (await saveExport(selection, value, asZip)) close();
    } catch (error) {
      toastError(t('Chưa xuất được'), error);
    } finally {
      setWriting(false);
    }
  };
  const copy = async () => {
    try {
      await copyText(await call('export.text', selection));
    } catch (error) {
      toastError(t('Không sao chép được'), error);
    }
  };

  const first = nodeOf(items?.[0]);
  const name = first ? nameOf(first) : '';
  const title = !chosen
    ? t('Xuất toàn bộ dữ liệu')
    : chosen.length === 1
      ? t('Xuất “{name}”', { name })
      : t('Xuất {count} mục', { count: chosen.length });

  return (
    <Dialog
      title={title}
      size="md"
      steady={isWriting}
      busy={isWriting}
      submitLabel={withSecrets ? t('Xuất kèm bí mật') : t('Xuất')}
      submitDisabled={!value || isStale || isEmpty || isBlocked || plan.problem !== null}
      onClose={close}
      onSubmit={() => void submit()}
      extra={
        value?.isText && (
          <Button icon={Copy} disabled={isStale || isBlocked} onClick={() => void copy()}>
            {withSecrets ? t('Sao chép kèm bí mật') : t('Sao chép')}
          </Button>
        )
      }
    >
      {canWiden && items && (
        <Segmented
          label={t('Xuất những gì')}
          value={isWide ? 'all' : 'here'}
          options={[
            // Không ghi tên ở đây: tên dài làm vỡ hàng nút, mà tiêu đề đã có tên rồi.
            { value: 'here', label: t('Mục đang mở') },
            { value: 'all', label: t('Toàn bộ dữ liệu') },
          ]}
          onChange={(next) => setWide(next === 'all')}
        />
      )}
      <Field id={formatId} label={t('Định dạng')} hint={FORMATS[format]?.about()}>
        <Select
          id={formatId}
          label={t('Định dạng')}
          value={format}
          options={formats.map(({ id }) => ({ value: id, label: FORMATS[id]?.name() ?? id }))}
          onChange={(next) => {
            setFormat(next);
            setOptions({});
          }}
        />
      </Field>
      {specs.length > 0 && (
        <OptionFields
          specs={specs}
          texts={optionTexts}
          values={options}
          onChange={(id, next) => setOptions((old) => ({ ...old, [id]: next }))}
        />
      )}
      {plan.problem && (
        <Banner
          kind="error"
          actions={<Button onClick={() => setAttempt((old) => old + 1)}>{t('Thử lại')}</Button>}
        >
          {sentence(plan.problem)}
        </Banner>
      )}
      {!value && !plan.problem && plan.isSlow && <Spinner instant />}
      {value && (
        <>
          <section className={styles.files} aria-label={t('File sẽ có')}>
            <Files plan={value} />
            {!value.archive && value.files.length > 1 && (
              <Segmented
                label={t('Lưu thành')}
                value={asZip ? 'zip' : 'folder'}
                options={[
                  { value: 'zip', label: t('Một file ZIP') },
                  { value: 'folder', label: t('Các file trong một thư mục') },
                ]}
                onChange={(next) => setAsZip(next === 'zip')}
              />
            )}
          </section>
          {value.unsaved.length > 0 && (
            <Banner kind="warn">
              {t('Còn chữ chưa lưu ở {names}. File xuất lấy bản đã lưu.', {
                names: value.unsaved.join(', '),
              })}
            </Banner>
          )}
          <Secrets
            plan={value}
            secrets={secrets}
            localValues={localValues}
            onSecrets={setSecrets}
            onLocalValues={setLocalValues}
            onLeave={close}
            onMoved={() => setAttempt((old) => old + 1)}
          />
          <Omissions notes={value.omissions} onLeave={close} />
        </>
      )}
    </Dialog>
  );
}

const SHOWN_FILES = 4;

function Files({ plan }: { plan: ExportPlan }) {
  const shown = plan.files.slice(0, SHOWN_FILES + (plan.files.length === SHOWN_FILES + 1 ? 1 : 0));
  const more = plan.files.length - shown.length;
  if (plan.files.length === 0) return <p>{t('Không có gì để xuất.')}</p>;
  return (
    <ul>
      {shown.map(({ name, size }) => (
        <li key={name}>
          <span className="mono">{name}</span>
          <span>{formatBytes(size)}</span>
        </li>
      ))}
      {more > 0 && <li>{t('và {count} file nữa', { count: more })}</li>}
    </ul>
  );
}
