import { useEffect, useState } from 'react';
import type { Field, HeaderPreset, VisibleVariable } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { onEngine } from '@/state/events';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { attempt } from '../items';
import { undoable } from '../undo';
import { Waiting } from '../Waiting';
import { insertPreset } from './insert';
import { PresetForm } from './PresetForm';
import styles from './presets.module.css';

export interface Draft {
  /** Empty means a new preset. */
  id: string;
  name: string;
  headers: Field[];
}

interface Props {
  /** The headers of the place being edited, to say beforehand what inserting changes. */
  rows: Field[];
  variables: VisibleVariable[];
  onInsert: (preset: HeaderPreset) => void;
  /** Opens this preset's editor directly instead of the list. */
  start?: Draft | undefined;
  close: () => void;
}

export const openPresets = (props: Omit<Props, 'close'>): Promise<unknown> =>
  openDialog((close) => <PresetDialog {...props} close={close} />);

function usePresets() {
  const [presets, setPresets] = useState<HeaderPreset[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [tries, setTries] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `tries` means read again
  useEffect(() => {
    let isGone = false;
    const read = () =>
      void call('presets.list').then(
        (list) => {
          if (isGone) return;
          setPresets(list);
          setProblem(null);
        },
        (error) => !isGone && setProblem(errorMessage(error)),
      );
    read();
    const stops = [onEngine('workspaceChanged', read), onEngine('resync', read)];
    return () => {
      isGone = true;
      for (const stop of stops) stop();
    };
  }, [tries]);
  return { presets, problem, retry: () => setTries((count) => count + 1) };
}

function PresetDialog({ rows, variables, onInsert, start, close }: Props) {
  const { presets, problem, retry } = usePresets();
  const [draft, setDraft] = useState<Draft | null>(start ?? null);
  if (draft) {
    return (
      <PresetForm
        draft={draft}
        variables={variables}
        onChange={setDraft}
        onDone={() => (start ? close() : setDraft(null))}
        close={close}
      />
    );
  }
  const insert = (preset: HeaderPreset) => {
    onInsert(preset);
    close();
  };
  return (
    <Dialog
      size="md"
      title={t('Header presets')}
      description={t('Shared with your team, since presets live in the workspace files.')}
      onClose={close}
      extra={
        <Button onClick={() => setDraft({ id: '', name: '', headers: [] })}>
          {t('New preset')}
        </Button>
      }
    >
      {problem !== null ? (
        <Banner
          kind="error"
          actions={
            <Button size="sm" onClick={retry}>
              {t('Try again')}
            </Button>
          }
        >
          {t("Couldn't read the presets")}. {problem}
        </Banner>
      ) : !presets ? (
        <Waiting />
      ) : presets.length === 0 ? (
        <p className={styles.empty}>
          {t(
            'No presets yet. Enter the headers you reuse in the table, then choose “Save as preset…”.',
          )}
        </p>
      ) : (
        <ul className={styles.list} aria-label={t('Header presets')}>
          {presets.map((preset) => (
            <Row
              key={preset.id}
              preset={preset}
              changes={insertPreset(rows, preset.headers).changed}
              onInsert={() => insert(preset)}
              onEdit={() => setDraft(preset)}
            />
          ))}
        </ul>
      )}
    </Dialog>
  );
}

interface RowProps {
  preset: HeaderPreset;
  changes: string[];
  onInsert: () => void;
  onEdit: () => void;
}

function Row({ preset, changes, onInsert, onEdit }: RowProps) {
  const { id, name, headers } = preset;
  const remove = async () => {
    const removed = await attempt(t("Couldn't delete the template"), () =>
      call('presets.remove', { id }),
    );
    if (!removed) return;
    undoable(t('Deleted preset “{name}”', { name }), () =>
      attempt(t("Couldn't restore the preset"), () => call('presets.save', removed)),
    );
  };
  return (
    <li>
      <div className={styles.words}>
        <span className={styles.name}>{name}</span>
        <span className={styles.note}>{headers.map((header) => header.name).join(', ')}</span>
        {changes.length > 0 && (
          <span className={styles.changes}>
            {t('Inserting will change {names}', { names: changes.join(', ') })}
          </span>
        )}
      </div>
      <Button size="sm" onClick={onInsert} aria-label={t('Insert preset {name}', { name })}>
        {t('Insert')}
      </Button>
      <Button
        size="sm"
        variant="ghost"
        onClick={onEdit}
        aria-label={t('Edit preset {name}', { name })}
      >
        {t('Edit')}
      </Button>
      <Button
        size="sm"
        variant="ghost"
        onClick={() => void remove()}
        aria-label={t('Delete preset {name}', { name })}
      >
        {t('Delete')}
      </Button>
    </li>
  );
}
