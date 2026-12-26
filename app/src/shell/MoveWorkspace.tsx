import { useState } from 'react';
import type { KnownWorkspace } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { lastPart } from '@/state/workspaces';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { TextField } from '@/ui/TextField';
import { toast } from '@/ui/toast';

interface Props {
  known: Pick<KnownWorkspace, 'id' | 'name' | 'path'>;
  close: () => void;
}

/** Hỏi chỗ mới rồi chuyển cả thư mục của workspace tới đó. */
export function MoveWorkspace({ known: { id, name, path }, close }: Props) {
  const [target, setTarget] = useState(path);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const change = (next: string) => {
    setTarget(next);
    setProblem(null);
  };
  const pick = async () => {
    const parent = await platform.pickFolder({ title: t('Chuyển vào trong thư mục nào?') });
    if (parent) change(`${parent.replace(/[\\/]+$/, '')}/${lastPart(path)}`);
  };
  const submit = async () => {
    setBusy(true);
    try {
      const moved = await call('workspace.move', { id, path: target.trim() });
      close();
      toast(t('Đã chuyển {name}', { name }), { kind: 'ok', description: moved });
    } catch (error) {
      setProblem(errorMessage(error));
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t('Chuyển {name} sang thư mục khác', { name })}
      description={t(
        'Cả thư mục cùng mọi file bên trong được chuyển đi. Nháp, lịch sử và giá trị bí mật vẫn đi theo workspace.',
      )}
      size="md"
      submitLabel={t('Chuyển')}
      submitDisabled={!target.trim() || target.trim() === path}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      <TextField
        label={t('Chỗ mới')}
        value={target}
        onChange={change}
        mono
        error={problem}
        hint={t('Thư mục này phải trống hoặc chưa có.')}
        action={<Button onClick={() => void pick()}>{t('Chọn…')}</Button>}
      />
    </Dialog>
  );
}
