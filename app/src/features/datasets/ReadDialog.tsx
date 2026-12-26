import { useEffect, useState } from 'react';
import type { DatasetLook, ReadOptions, SourceDoc } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Spinner } from '@/ui/Spinner';
import styles from './AddSourceDialog.module.css';
import { change } from './actions';
import { PreviewTable } from './PreviewTable';
import { ReadOptionFields } from './ReadOptionFields';

/** Sửa cách đọc file của một nguồn đã có. */
export const editReading = (id: string, source: SourceDoc) =>
  openDialog<void>((close) => <ReadDialog id={id} source={source} close={close} />);

export const readOptionsOf = ({ csv, json, sheet, skip, columns }: SourceDoc): ReadOptions => ({
  ...(csv ? { csv } : {}),
  ...(json ? { json } : {}),
  ...(sheet ? { sheet } : {}),
  ...(skip ? { skip } : {}),
  ...(columns ? { columns } : {}),
});

function ReadDialog({ id, source, close }: { id: string; source: SourceDoc; close: () => void }) {
  const [options, setOptions] = useState<ReadOptions>(() => readOptionsOf(source));
  const [look, setLook] = useState<DatasetLook | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  useEffect(() => {
    let stale = false;
    call('dataset.look', { path: source.path, options }).then(
      (found) => {
        if (stale) return;
        setLook(found);
        setProblem(null);
      },
      async (error) => {
        if (stale) return;
        setProblem(errorMessage(error));
        // Cách đọc đã lưu không còn hợp với file: vẫn cần các ô để chọn lại.
        const guessed = await call('dataset.look', { path: source.path, options: {} }).catch(
          () => null,
        );
        if (!stale && guessed) setLook((current) => current ?? guessed);
      },
    );
    return () => {
      stale = true;
    };
  }, [source.path, options]);

  const submit = async () => {
    const saved = await change(id, ({ sources }) => ({
      sources: sources.map((one) => {
        if (one.id !== source.id) return one;
        const { csv: _, json: __, sheet: ___, skip: ____, columns: _____, ...rest } = one;
        return { ...rest, ...options };
      }),
    }));
    if (saved) close();
  };
  return (
    <Dialog
      title={t('Cách đọc “{name}”', { name: source.name })}
      size="lg"
      onClose={close}
      onSubmit={() => void submit()}
      submitLabel={t('Lưu')}
      submitDisabled={!look || problem !== null}
    >
      {look && <ReadOptionFields look={look} options={options} onChange={setOptions} />}
      {problem && <Banner kind="error">{problem}</Banner>}
      {look ? (
        <PreviewTable
          look={look}
          forced={options.columns ?? {}}
          onForce={(column, kind) =>
            setOptions(({ columns: { [column]: _, ...rest } = {}, ...others }) => ({
              ...others,
              columns: kind ? { ...rest, [column]: kind } : rest,
            }))
          }
        />
      ) : (
        !problem && (
          <div className={styles.waiting}>
            <Spinner size={18} />
          </div>
        )
      )}
    </Dialog>
  );
}
