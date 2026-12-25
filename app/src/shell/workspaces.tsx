import { useEffect, useState } from 'react';
import type { FolderInfo } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { fold } from '@/search/match';
import { createWorkspace, openWorkspace, useSession } from '@/state/session';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';

const folderName = (name: string) =>
  fold(name)
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '') || 'workspace';

const lastPart = (path: string) => path.split(/[\\/]/).findLast(Boolean) ?? path;

export async function pickAndOpen(): Promise<void> {
  const path = await platform.pickFolder({ title: t('Mở thư mục') });
  if (!path) return;
  const { exists, isWorkspace } = await call('workspace.inspect', { path });
  if (isWorkspace) await openWorkspace(path);
  // Thư mục thường, ví dụ một repo code: hỏi rồi mới tạo file của app trong đó.
  else await startCreating({ path, name: exists ? lastPart(path) : '' });
}

export async function startCreating(initial: Partial<Draft> = {}): Promise<void> {
  await openDialog((close) => <CreateDialog initial={initial} close={close} />);
}

interface Draft {
  name: string;
  path: string;
}

function CreateDialog({ initial, close }: { initial: Partial<Draft>; close: () => void }) {
  const home = useSession((state) => state.app?.workspacesDir ?? '');
  const [name, setName] = useState(initial.name ?? '');
  const [chosen, setChosen] = useState(initial.path ?? null);
  const [folder, setFolder] = useState<FolderInfo | null>(null);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const path = chosen ?? `${home}/${folderName(name)}`;

  useEffect(() => {
    let stale = false;
    call('workspace.inspect', { path })
      .then((info) => !stale && setFolder(info))
      .catch(() => !stale && setFolder(null));
    return () => {
      stale = true;
    };
  }, [path]);

  const submit = async () => {
    setBusy(true);
    try {
      if (folder?.isWorkspace) await openWorkspace(path);
      else await createWorkspace(path, name.trim());
      close();
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  const pick = async () => {
    const picked = await platform.pickFolder({ title: t('Chọn thư mục'), start: home });
    if (picked) setChosen(picked);
  };

  return (
    <Dialog
      title={t('Tạo workspace')}
      description={t('Mỗi workspace là một thư mục chứa các file đọc được, đưa vào Git được.')}
      size="md"
      submitLabel={folder?.isWorkspace ? t('Mở') : t('Tạo')}
      submitDisabled={!folder?.isWorkspace && !name.trim()}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      <TextField
        label={t('Tên')}
        value={name}
        onChange={setName}
        placeholder={t('Ví dụ: Dự án thanh toán')}
        autoFocus
      />
      <TextField
        label={t('Thư mục')}
        value={path}
        onChange={setChosen}
        mono
        error={problem}
        hint={hintFor(folder)}
        action={<Button onClick={() => void pick()}>{t('Chọn…')}</Button>}
      />
    </Dialog>
  );
}

function hintFor(folder: FolderInfo | null): string {
  if (folder?.isWorkspace) return t('Thư mục này đã là một workspace, bấm Mở để dùng tiếp.');
  if (folder?.hasFiles)
    return t('Thư mục đang có file khác. App chỉ thêm file của mình, không đụng vào chúng.');
  return t('Thư mục sẽ được tạo nếu chưa có.');
}
