import { useState } from 'react';
import { FieldTable } from '@/editor/FieldTable';
import type { Field, VisibleVariable } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { Banner } from '@/ui/Notice';
import { TextField } from '@/ui/TextField';
import { HEADER_NAMES, headerValues } from '../headerNames';
import { moveToSecret } from '../secrets';
import { isWrittenSecret } from './insert';
import type { Draft } from './PresetDialog';
import styles from './presets.module.css';

interface Props {
  draft: Draft;
  variables: VisibleVariable[];
  onChange: (draft: Draft) => void;
  /** Saved, or the user gave up editing. */
  onDone: () => void;
  close: () => void;
}

/** Edits a preset's name and headers. */
export function PresetForm({ draft, variables, onChange, onDone, close }: Props) {
  const { id, name, headers } = draft;
  const [problem, setProblem] = useState<string | null>(null);
  const setHeaders = (headers: Field[]) => onChange({ ...draft, headers });
  const save = async () => {
    try {
      await call('presets.save', { preset: { id, name, headers } });
      onDone();
    } catch (error) {
      setProblem(errorMessage(error));
    }
  };
  const written = headers.flatMap((header, index) =>
    header.enabled && isWrittenSecret(header) ? [{ header, index }] : [],
  );
  return (
    <Dialog
      size="lg"
      title={id ? t('Edit header preset') : t('Save header preset')}
      onClose={close}
      onDismiss={onDone}
      steady
      extra={
        <div className={styles.answers}>
          <Button variant="ghost" onClick={onDone}>
            {t('Cancel')}
          </Button>
          <Button variant="primary" disabled={!name.trim()} onClick={() => void save()}>
            {t('Save preset')}
          </Button>
        </div>
      }
    >
      <TextField
        label={t('Preset name')}
        value={name}
        onChange={(name) => {
          setProblem(null);
          onChange({ ...draft, name });
        }}
        error={problem ?? undefined}
        onKeyDown={(event) => {
          if (event.key === 'Enter' && !event.nativeEvent.isComposing) void save();
        }}
      />
      <FieldTable
        label={t('Preset headers')}
        rows={headers}
        onChange={setHeaders}
        variables={variables}
        names={HEADER_NAMES}
        valuesFor={headerValues}
      />
      {written.map(({ header, index }) => (
        <Banner
          key={index}
          kind="warn"
          actions={
            <Button
              size="sm"
              onClick={async () => {
                const moved = await moveToSecret({
                  name: header.name,
                  value: header.value ?? '',
                  place: null,
                });
                if (moved) setHeaders(headers.with(index, { ...header, value: moved }));
              }}
            >
              {t('Move to a secret variable')}
            </Button>
          }
        >
          {t('“{name}” has its value written out, so anyone who opens the workspace can read it.', {
            name: header.name,
          })}
        </Banner>
      ))}
    </Dialog>
  );
}
