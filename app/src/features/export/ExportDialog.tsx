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
    // What was just typed may still be waiting to be written.
    await writeNow();
    return { key, plan: await call('export.plan', selection) };
  });
  const value = plan.value?.plan;
  // The old plan stays on screen to avoid flicker, but its file name and count are no longer right.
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
      toastError(t('Could not export'), error);
    } finally {
      setWriting(false);
    }
  };
  const copy = async () => {
    try {
      await copyText(await call('export.text', selection));
    } catch (error) {
      toastError(t("Couldn't copy"), error);
    }
  };

  const first = nodeOf(items?.[0]);
  const name = first ? nameOf(first) : '';
  const title = !chosen
    ? t('Export all data')
    : chosen.length === 1
      ? t('Export “{name}”', { name })
      : t('Export {count} {count:item|items}', { count: chosen.length });

  return (
    <Dialog
      title={title}
      size="md"
      steady={isWriting}
      busy={isWriting}
      submitLabel={withSecrets ? t('Export with secrets') : t('Export')}
      submitDisabled={!value || isStale || isEmpty || isBlocked || plan.problem !== null}
      onClose={close}
      onSubmit={() => void submit()}
      extra={
        value?.isText && (
          <Button icon={Copy} disabled={isStale || isBlocked} onClick={() => void copy()}>
            {withSecrets ? t('Copy with secrets') : t('Copy')}
          </Button>
        )
      }
    >
      {canWiden && items && (
        <Segmented
          label={t('What to export')}
          value={isWide ? 'all' : 'here'}
          options={[
            // No name here: a long name breaks the button row, and the title already has it.
            { value: 'here', label: t('The open item') },
            { value: 'all', label: t('All data') },
          ]}
          onChange={(next) => setWide(next === 'all')}
        />
      )}
      <Field id={formatId} label={t('Format')} hint={FORMATS[format]?.about()}>
        <Select
          id={formatId}
          label={t('Format')}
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
          actions={<Button onClick={() => setAttempt((old) => old + 1)}>{t('Try again')}</Button>}
        >
          {sentence(plan.problem)}
        </Banner>
      )}
      {!value && !plan.problem && plan.isSlow && <Spinner instant />}
      {value && (
        <>
          <section className={styles.files} aria-label={t('Files to be written')}>
            <Files plan={value} />
            {!value.archive && value.files.length > 1 && (
              <Segmented
                label={t('Save as')}
                value={asZip ? 'zip' : 'folder'}
                options={[
                  { value: 'zip', label: t('One ZIP file') },
                  { value: 'folder', label: t('Files in a folder') },
                ]}
                onChange={(next) => setAsZip(next === 'zip')}
              />
            )}
          </section>
          {value.unsaved.length > 0 && (
            <Banner kind="warn">
              {t('There are unsaved changes in {names}. The export uses the saved version.', {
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
  if (plan.files.length === 0) return <p>{t('Nothing to export.')}</p>;
  return (
    <ul>
      {shown.map(({ name, size }) => (
        <li key={name}>
          <span className="mono">{name}</span>
          <span>{formatBytes(size)}</span>
        </li>
      ))}
      {more > 0 && <li>{t('and {count} more {count:file|files}', { count: more })}</li>}
    </ul>
  );
}
