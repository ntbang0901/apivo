import { useState } from 'react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { ask, openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { toast, toastError } from '@/ui/toast';
import { refresh, useGit } from './state';

export async function addRemote(): Promise<void> {
  const current = useGit.getState().status?.remotes.find(({ name }) => name === 'origin');
  const url = await ask({
    title: current ? t('Đổi địa chỉ remote') : t('Thêm remote'),
    label: t('Địa chỉ repo, ví dụ git@github.com:nhom/kho.git'),
    initial: current?.url ?? '',
    submitLabel: t('Lưu§nút'),
  });
  // Địa chỉ đang hiện đã bỏ tên đăng nhập và mật khẩu, ghi lại nguyên nó là làm mất chúng.
  if (!url || url === current?.url) return;
  try {
    await call('git.addRemote', { url });
    toast(t('Đã đặt remote origin'), { kind: 'ok' });
  } catch (error) {
    toastError(t('Chưa đặt được remote'), error);
  }
  void refresh();
}

/** Tên và email mà git ghi vào mỗi commit, chỉ đặt cho repo này. */
export function setIdentity(): Promise<unknown> {
  return openDialog((close) => <IdentityDialog close={() => close()} />);
}

function IdentityDialog({ close }: { close: () => void }) {
  const [name, setName] = useState('');
  const [email, setEmail] = useState('');
  const save = async () => {
    try {
      await call('git.identity', { name: name.trim(), email: email.trim() });
      useGit.setState({ problem: null });
      close();
    } catch (error) {
      toastError(t('Chưa lưu được tên và email'), error);
    }
  };
  return (
    <Dialog
      title={t('Tên và email trên commit')}
      description={t('Chỉ đặt cho repo này, cấu hình git của máy giữ nguyên.')}
      submitLabel={t('Lưu§nút')}
      submitDisabled={!name.trim() || !email.trim()}
      onClose={close}
      onSubmit={() => void save()}
    >
      <TextField label={t('Tên')} value={name} onChange={setName} autoFocus />
      <TextField label="Email" value={email} onChange={setEmail} />
    </Dialog>
  );
}
