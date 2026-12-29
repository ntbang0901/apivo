import { Save, SendHorizontal, X } from 'lucide-react';
import type { PayloadKind } from '@/engine/api';
import { allowHost } from '@/features/parts/allowHost';
import { PayloadEditor } from '@/features/parts/payload/PayloadEditor';
import { t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { editDoc, useDoc } from '@/state/docs';
import { useParent } from '@/state/inherited';
import { useVariables } from '@/state/variables';
import { Button, IconButton } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { dismissHeld, send, sendComposed } from './live';
import styles from './MessageSection.module.css';
import { SavedMessages } from './SavedMessages';
import { saveComposed, updateSaved, useLoadedMessage } from './saved';
import { isOpen, useSockets } from './store';

const KINDS: readonly PayloadKind[] = ['text', 'json', 'xml', 'html', 'base64', 'hex'];

/** Saved messages on the left, the message being written on the right. */
export function MessageSection({ id }: { id: string }) {
  const doc = useDoc<'websocket'>(id);
  const variables = useVariables(useParent(id));
  if (!doc) return null;
  return (
    <div className={styles.section}>
      <SavedMessages id={id} messages={doc.messages} />
      <div className={styles.composer}>
        <Held id={id} />
        <PayloadEditor
          id={id}
          label={t('Message content')}
          kinds={KINDS}
          value={doc.message}
          onChange={(message) => editDoc<'websocket'>(id, { message })}
          variables={variables}
          place="/message/text"
          actions={<Actions id={id} />}
        />
      </div>
    </div>
  );
}

function Actions({ id }: { id: string }) {
  const doc = useDoc<'websocket'>(id);
  const open = useSockets((state) => isOpen(state.tabs[id]));
  const loadedId = useLoadedMessage((all) => all[id]);
  const keys = useShortcut('request.send');
  if (!doc) return null;
  const loaded = doc.messages.find((one) => one.id === loadedId);
  const isSame = loaded && loaded.type === doc.message.type && loaded.text === doc.message.text;
  return (
    <>
      {loaded && !isSame && (
        <Button size="sm" onClick={() => updateSaved(id, loaded.id)}>
          {t('Update saved message')}
        </Button>
      )}
      {!isSame && (
        <Button size="sm" variant="ghost" icon={Save} onClick={() => saveComposed(id)}>
          {loaded ? t('Save as new message') : t('Save message')}
        </Button>
      )}
      {!open && <span className={styles.off}>{t('Not connected')}</span>}
      <Button
        size="sm"
        variant="primary"
        icon={SendHorizontal}
        shortcut={open ? keys : undefined}
        onClick={() => void sendComposed(id)}
      >
        {open ? t('Send') : t('Connect and send')}
      </Button>
    </>
  );
}

/** A message just held back because the vault does not allow this host. */
function Held({ id }: { id: string }) {
  const held = useSockets((state) => state.tabs[id]?.held);
  if (!held) return null;
  const { barred, message } = held;
  const allow = async () => {
    if (await allowHost(barred)) await send(id, message);
  };
  return (
    <Banner
      kind="warn"
      actions={
        <>
          <Button size="sm" onClick={() => void allow()}>
            {t('Allow this host and send')}
          </Button>
          <IconButton
            size="sm"
            icon={X}
            label={t("Don't send this message")}
            onClick={() => dismissHeld(id)}
          />
        </>
      }
    >
      {t('Not sent. The vault value {name} is not allowed to reach {host}', {
        name: barred.name,
        host: barred.host,
      })}
    </Banner>
  );
}
