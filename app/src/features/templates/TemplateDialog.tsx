import { useState } from 'react';
import type { TemplateInfo } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { useLoaded } from '@/features/parts/useLoaded';
import { currentLanguage, t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { confirm } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { createFrom } from './actions';
import styles from './TemplateDialog.module.css';
import { TemplateForm } from './TemplateForm';
import { TemplateList } from './TemplateList';

interface Props {
  /** The preselected template. */
  first: string | null;
  close: () => void;
}

/** Creates a collection from a template: choose it, look inside, fill what it asks. */
export function TemplateDialog({ first, close }: Props) {
  const { value, problem } = useLoaded('list', () =>
    call('template.list', { language: currentLanguage() }),
  );
  const [removed, setRemoved] = useState<string[]>([]);
  const list = value?.filter(({ id }) => !removed.includes(id));
  const [chosen, setChosen] = useState(first);
  // Remembered per template, so switching around keeps what was filled in.
  const [names, setNames] = useState<Record<string, string>>({});
  const [values, setValues] = useState<Record<string, Record<string, string>>>({});
  const [busy, setBusy] = useState(false);
  const current = list?.find(({ id }) => id === chosen) ?? list?.[0];
  const { value: view, problem: broken } = useLoaded(
    current && !current.problem ? current.id : null,
    () => call('template.read', { id: current?.id ?? '', language: currentLanguage() }),
  );
  const id = current?.id ?? '';
  const name = names[id] ?? current?.name ?? '';

  const submit = async () => {
    setBusy(true);
    const isDone = await createFrom(id, name.trim(), values[id] ?? {});
    setBusy(false);
    if (isDone) close();
  };
  const remove = async ({ id, name }: TemplateInfo) => {
    const isAgreed = await confirm({
      title: t('Delete the template “{name}”?', { name }),
      message: t("This can't be undone. Collections already created from it are not affected."),
      confirmLabel: t('Delete template'),
      danger: true,
    });
    if (!isAgreed) return;
    await attempt(t("Couldn't delete the template"), async () => {
      await call('template.remove', { id });
      setRemoved([...removed, id]);
    });
  };

  return (
    <Dialog
      title={t('Create a collection from a template')}
      size="lg"
      flush
      submitLabel={t('Create collection')}
      submitDisabled={!view || !name.trim()}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      {list && (
        <div className={styles.panes}>
          <TemplateList list={list} current={id} onChoose={setChosen} onRemove={remove} />
          {(current?.problem ?? broken) && (
            <Banner kind="error">{current?.problem ?? broken}</Banner>
          )}
          {view && (
            <TemplateForm
              key={id}
              view={view}
              name={name}
              onName={(name) => setNames({ ...names, [id]: name })}
              values={values[id] ?? {}}
              onValues={(next) => setValues({ ...values, [id]: next })}
            />
          )}
        </div>
      )}
    </Dialog>
  );
}
