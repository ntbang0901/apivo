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
  /** Đã lưu, hoặc người dùng thôi sửa. */
  onDone: () => void;
  close: () => void;
}

/** Sửa tên và các header của một mẫu. */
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
      title={id ? t('Sửa mẫu header') : t('Lưu mẫu header')}
      onClose={close}
      onDismiss={onDone}
      steady
      extra={
        <div className={styles.answers}>
          <Button variant="ghost" onClick={onDone}>
            {t('Hủy')}
          </Button>
          <Button variant="primary" disabled={!name.trim()} onClick={() => void save()}>
            {t('Lưu mẫu§header')}
          </Button>
        </div>
      }
    >
      <TextField
        label={t('Tên mẫu§header')}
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
        label={t('Header của mẫu')}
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
              {t('Cất vào biến bí mật')}
            </Button>
          }
        >
          {t('“{name}” đang ghi thẳng giá trị, ai mở workspace cũng đọc được.', {
            name: header.name,
          })}
        </Banner>
      ))}
    </Dialog>
  );
}
