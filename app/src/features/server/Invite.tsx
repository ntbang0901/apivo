import { useState } from 'react';
import { APP_NAME } from '@/brand/name';
import type { Invitation } from '@/engine/api';
import { t } from '@/i18n';
import { copyText } from '@/ui/copy';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { loseIt, Secret } from './Secret';
import styles from './server.module.css';
import { momentOf } from './words';

/** The message to send to the person, in English like the one the server itself prints. */
const messageFor = ({ login, link, code }: Invitation) =>
  [
    `Open ${APP_NAME} and paste this invite link:`,
    link,
    `Username: ${login}`,
    'One-time code, typed as the password (works once):',
    code,
  ].join('\n');

function Invite({ invitation, close }: { invitation: Invitation; close: () => void }) {
  const [kept, setKept] = useState(false);
  const leave = async () => {
    if (kept || (await loseIt(t('The one-time code')))) close();
  };
  return (
    <Dialog
      title={t('Send this to {name}', { name: invitation.login })}
      description={t(
        'Send it privately. The code works once, until {time}, and is shown only now.',
        { time: momentOf(invitation.expiresAt) },
      )}
      size="md"
      cancelLabel={t('Done')}
      onClose={() => void leave()}
      steady
      submitLabel={t('Copy message')}
      onSubmit={async () => {
        if (await copyText(messageFor(invitation))) setKept(true);
      }}
    >
      <div className={styles.form}>
        <Secret label={t('Invite link')} value={invitation.link} onCopied={() => {}} />
        <Secret label={t('One-time code')} value={invitation.code} onCopied={() => setKept(true)} />
      </div>
    </Dialog>
  );
}

export const showInvitation = (invitation: Invitation): Promise<unknown> =>
  openDialog((close) => <Invite invitation={invitation} close={close} />);
