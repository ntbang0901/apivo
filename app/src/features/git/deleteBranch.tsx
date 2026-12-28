/** Xóa một nhánh: hỏi khi có thứ sẽ mất hay còn bản trên remote, rồi cho hoàn tác. */
import { useState } from 'react';
import { call } from '@/engine/client';
import { undoable } from '@/features/parts/undo';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import { during } from './actions';

interface Loss {
  unmerged: boolean;
  unmergedWithRemote: boolean;
  upstream: string | null;
}

const failed = () => t('Chưa xóa được nhánh');

/** `true` khi đã xóa. */
export async function deleteBranch(name: string): Promise<boolean> {
  const loss = await during('branch', failed(), () => call('git.branchLoss', { name }));
  if (!loss) return false;
  const { upstream, unmerged } = loss.value;
  let remote = false;
  if (unmerged || upstream) {
    const choice = await openDialog<boolean>((close) => (
      <ConfirmDelete name={name} loss={loss.value} close={close} />
    ));
    if (choice === undefined) return false;
    remote = choice;
  }
  const gone = await during('branch', failed(), (job) =>
    call('git.deleteBranch', { name, remote, job }),
  );
  if (!gone) return false;
  const { head } = gone.value;
  undoable(t('Đã xóa nhánh {name}', { name }), () =>
    during('branch', t('Chưa tạo lại được nhánh'), (job) =>
      call('git.restoreBranch', {
        name,
        head,
        upstream: gone.value.upstream,
        pushed: remote,
        job,
      }),
    ),
  );
  return true;
}

interface Props {
  name: string;
  loss: Loss;
  /** `true` là xóa cả nhánh trên remote. Không trả gì là thôi. */
  close: (remote?: boolean) => void;
}

function ConfirmDelete({ name, loss, close }: Props) {
  const [remote, setRemote] = useState(false);
  const isLost = remote ? loss.unmergedWithRemote : loss.unmerged;
  return (
    <Dialog
      title={t('Xóa nhánh {name}?', { name })}
      submitLabel={t('Xóa nhánh')}
      danger
      onClose={() => close()}
      onSubmit={() => close(remote)}
    >
      {isLost ? (
        <Banner kind="warn">
          {t(
            'Nhánh này có commit chưa gộp vào đâu cả. Xóa xong thì chỉ còn lấy lại được bằng Hoàn tác.',
          )}
        </Banner>
      ) : (
        <p>{t('Commit của nhánh này vẫn còn ở nhánh khác.')}</p>
      )}
      {loss.upstream && (
        <Checkbox
          label={t('Xóa cả {branch} trên remote, với mọi người', { branch: loss.upstream })}
          checked={remote}
          onChange={setRemote}
        />
      )}
    </Dialog>
  );
}
