import { Database } from 'lucide-react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { isInUse } from '@/shell/openSections';
import type { FileDrop } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { useSession } from '@/state/session';
import { useTabs } from '@/state/tabs';
import { isDialogOpen } from '@/ui/dialogs';
import { toastError } from '@/ui/toast';
import { DropHint } from '../parts/DropHint';
import { addSource } from './AddSourceDialog';
import { DATA_FILES } from './actions';

/** Sends one chunk at a time so a large file does not sit whole in one message. */
const PIECE = 2 * 1024 * 1024;

const isData = (name: string) =>
  DATA_FILES.extensions.includes(name.split('.').pop()?.toLowerCase() ?? '');

/** A dataset is being viewed: the Data list is open in the sidebar, or the active tab is a dataset. */
const activeDataset = (): string | null => {
  const { active } = useTabs.getState();
  return active?.type === 'item' && docOf(active.id)?.doc.kind === 'dataset' ? active.id : null;
};

const toBase64 = (bytes: Uint8Array): string => {
  let text = '';
  for (let at = 0; at < bytes.length; at += 0x8000) {
    text += String.fromCharCode(...bytes.subarray(at, at + 0x8000));
  }
  return btoa(text);
};

async function upload(file: File): Promise<string> {
  const id = crypto.randomUUID();
  let path = '';
  for (let offset = 0; offset === 0 || offset < file.size; offset += PIECE) {
    const bytes = new Uint8Array(await file.slice(offset, offset + PIECE).arrayBuffer());
    ({ path } = await call('dataset.upload', {
      id,
      name: file.name,
      offset,
      data: toBase64(bytes),
    }));
  }
  return path;
}

async function take(files: File[]): Promise<void> {
  const into = activeDataset();
  try {
    for (const file of files) {
      const path = await upload(file);
      await addSource({ path, dataset: into, dropped: true });
    }
  } catch (error) {
    toastError(t("Couldn't accept the file"), error);
  }
}

export const dataDrop: FileDrop = {
  id: 'datasets',
  order: 5,
  accepts: () =>
    useSession.getState().phase === 'open' &&
    !isDialogOpen() &&
    (isInUse('datasets') || activeDataset() !== null),
  overlay: () => (
    <DropHint icon={Database} title={t('Drop data files here')}>
      {t('CSV, JSON or Excel. Dropping onto an open dataset adds a source to it.')}
    </DropHint>
  ),
  take: (data) => {
    const files = [...data.files].filter((file) => isData(file.name));
    if (files.length) return take(files);
    toastError(
      t("Couldn't accept the file"),
      t('Only CSV, TSV, JSON, NDJSON and Excel files can be read.'),
    );
  },
};
