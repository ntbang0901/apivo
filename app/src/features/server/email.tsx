import { useState } from 'react';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { openDialog } from '@/ui/dialogs';
import { TextField } from '@/ui/TextField';
import { Doing } from './Doing';

function SetEmail({
  server,
  current,
  close,
}: {
  server: string;
  current: string;
  close: (saved?: true) => void;
}) {
  const [email, setEmail] = useState(current);
  return (
    <Doing
      server={server}
      title={t('Email for password reset')}
      description={t('If you forget your password, a link goes here. Leave it empty to remove it.')}
      submitLabel={t('Save')}
      work={async () => {
        await call('remote.setEmail', { server, email });
        return true as const;
      }}
      close={close}
    >
      <TextField
        label={t('Email')}
        type="email"
        data-first-focus
        value={email}
        onChange={setEmail}
      />
    </Doing>
  );
}

/** Whether the address was saved. */
export async function setEmail(server: string, current: string): Promise<boolean> {
  const saved = await openDialog<true>((close) => (
    <SetEmail server={server} current={current} close={close} />
  ));
  return saved === true;
}
