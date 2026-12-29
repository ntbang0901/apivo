import { useEffect, useState } from 'react';
import type { DatasetLook, ReadOptions, SourceDoc } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Skeleton } from '@/ui/Skeleton';
import { PreviewTable } from './PreviewTable';
import { change } from './parts';
import { ReadOptionFields } from './ReadOptionFields';

/** Edits how an existing source's file is read. */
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
        // The saved reading settings no longer fit the file: the fields are still needed to choose again.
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
      title={t('How “{name}” is read', { name: source.name })}
      size="lg"
      onClose={close}
      onSubmit={() => void submit()}
      submitLabel={t('Save')}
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
        !problem && <Skeleton />
      )}
    </Dialog>
  );
}
