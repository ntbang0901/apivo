import { useState } from 'react';
import { t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { NumberField, TextField } from '@/ui/TextField';
import { disconnect } from './live';

/** RFC 6455: a close frame carries at most 123 bytes of reason. */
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
  // The other codes are for libraries' own use; an app must not send them.
  const sendable = code !== null && (code === 1000 || (code >= 3000 && code <= 4999));
  const long = new TextEncoder().encode(reason).length > MOST_REASON;
  return (
    <Dialog
      title={t('Disconnect with a code')}
      submitLabel={t('Disconnect')}
      submitDisabled={!sendable || long}
      onClose={() => close()}
      onSubmit={() => sendable && close({ code, reason })}
    >
      <NumberField
        label={t('Close code')}
        hint={t('1000 is a normal close, 3000 to 4999 are codes of your own application.')}
        error={sendable ? null : t('Use 1000, or a number from 3000 to 4999')}
        value={code}
        onChange={setCode}
      />
      <TextField
        label={t('Reason, optional')}
        error={long ? t('The reason is longer than 123 bytes') : null}
        value={reason}
        onChange={setReason}
      />
    </Dialog>
  );
}
