import { useState } from 'react';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { NumberField, TextField } from '@/ui/TextField';
import { disconnect } from './live';

/** RFC 6455: khung đóng mang nhiều nhất 123 byte lý do. */
const MOST_REASON = 123;

interface Goodbye {
  code: number;
  reason: string;
}

export async function closeWithCode(id: string): Promise<void> {
  const goodbye = await openDialog<Goodbye>((close) => <CloseDialog close={close} />);
  if (goodbye) await disconnect(id, goodbye.code, goodbye.reason);
}

function CloseDialog({ close }: { close: (goodbye?: Goodbye) => void }) {
  const [code, setCode] = useState<number | null>(1000);
  const [reason, setReason] = useState('');
  // Những mã còn lại dành cho thư viện tự dùng, app không được gửi.
  const sendable = code !== null && (code === 1000 || (code >= 3000 && code <= 4999));
  const long = new TextEncoder().encode(reason).length > MOST_REASON;
  return (
    <Dialog
      title={t('Ngắt với mã')}
      submitLabel={t('Ngắt')}
      submitDisabled={!sendable || long}
      onClose={() => close()}
      onSubmit={() => sendable && close({ code, reason })}
    >
      <NumberField
        label={t('Mã đóng')}
        hint={t('1000 là đóng bình thường, 3000 tới 4999 là mã riêng của ứng dụng.')}
        error={sendable ? null : t('Dùng 1000, hoặc một số từ 3000 tới 4999')}
        value={code}
        onChange={setCode}
      />
      <TextField
        label={t('Lý do, không bắt buộc')}
        error={long ? t('Lý do dài quá 123 byte') : null}
        value={reason}
        onChange={setReason}
      />
    </Dialog>
  );
}
