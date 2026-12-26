import { Database } from 'lucide-react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import type { FileDrop } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { recall } from '@/state/memory';
import { useSession } from '@/state/session';
import { useTabs } from '@/state/tabs';
import { isDialogOpen } from '@/ui/dialogs';
import { toastError } from '@/ui/toast';
import { DropHint } from '../parts/DropHint';
import { addSource } from './AddSourceDialog';
import { DATA_FILES } from './actions';

/** Mỗi mẩu gửi một lượt, để file lớn không nằm cả trong một tin. */
const PIECE = 2 * 1024 * 1024;

const isData = (name: string) =>
  DATA_FILES.extensions.includes(name.split('.').pop()?.toLowerCase() ?? '');

/** Đang xem dataset: danh sách Dữ liệu mở ở thanh bên, hoặc tab đang làm việc là một dataset. */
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
      const doc = into ? docOf(into)?.doc : undefined;
      const taken = doc?.kind === 'dataset' ? doc.sources.map((source) => source.name) : [];
      await addSource({ path, dataset: into, taken, dropped: true });
    }
  } catch (error) {
    toastError(t('Chưa nhận được file'), error);
  }
}

export const dataDrop: FileDrop = {
  id: 'datasets',
  order: 5,
  accepts: () =>
    useSession.getState().phase === 'open' &&
    !isDialogOpen() &&
    (recall<string | null>('sidebar', 'collections') === 'datasets' || activeDataset() !== null),
  overlay: () => (
    <DropHint icon={Database} title={t('Thả file dữ liệu vào đây')}>
      {t('CSV, JSON hoặc Excel. Thả lên dataset đang mở là thêm nguồn cho nó.')}
    </DropHint>
  ),
  take: (data) => {
    const files = [...data.files].filter((file) => isData(file.name));
    if (files.length) return take(files);
    toastError(t('Chưa nhận được file'), t('Chỉ đọc được CSV, TSV, JSON, NDJSON và file Excel.'));
  },
};
