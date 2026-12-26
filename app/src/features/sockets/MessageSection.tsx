import { Save, SendHorizontal, X } from 'lucide-react';
import { useState } from 'react';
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
import { dismissHeld, isOpen, send, sendComposed, useSockets } from './live';
import styles from './MessageSection.module.css';
import { SavedMessages } from './SavedMessages';
import { saveComposed, updateSaved, useLoadedMessage } from './saved';

const KINDS: readonly PayloadKind[] = ['text', 'json', 'xml', 'html', 'base64', 'hex'];

/** Tin đã lưu bên trái, tin đang soạn bên phải. */
export function MessageSection({ id }: { id: string }) {
  const doc = useDoc<'websocket'>(id);
  const variables = useVariables(useParent(id));
  const [renaming, setRenaming] = useState<string | null>(null);
  if (!doc) return null;
  return (
    <div className={styles.section}>
      <SavedMessages id={id} messages={doc.messages} renaming={renaming} onRename={setRenaming} />
      <div className={styles.composer}>
        <Held id={id} />
        <PayloadEditor
          id={id}
          label={t('Nội dung tin')}
          kinds={KINDS}
          value={doc.message}
          onChange={(message) => editDoc<'websocket'>(id, { message })}
          variables={variables}
          place="/message/text"
          actions={<Actions id={id} onSaved={setRenaming} />}
        />
      </div>
    </div>
  );
}

function Actions({ id, onSaved }: { id: string; onSaved: (message: string | null) => void }) {
  const doc = useDoc<'websocket'>(id);
  const open = useSockets((state) => isOpen(state.tabs[id]));
  const loadedId = useLoadedMessage((all) => all[id]);
  const keys = useShortcut('request.send');
  if (!doc) return null;
  const loaded = doc.messages.find((one) => one.id === loadedId);
  const isSame = loaded && loaded.type === doc.message.type && loaded.text === doc.message.text;
  const save = () => onSaved(saveComposed(id));
  return (
    <>
      {loaded && !isSame && (
        <Button size="sm" onClick={() => updateSaved(id, loaded.id)}>
          {t('Cập nhật tin đã lưu')}
        </Button>
      )}
      {!isSame && (
        <Button size="sm" variant="ghost" icon={Save} onClick={save}>
          {loaded ? t('Lưu thành tin mới') : t('Lưu tin')}
        </Button>
      )}
      {!open && <span className={styles.off}>{t('Chưa nối')}</span>}
      <Button
        size="sm"
        variant="primary"
        icon={SendHorizontal}
        shortcut={open ? keys : undefined}
        onClick={() => void sendComposed(id)}
      >
        {open ? t('Gửi') : t('Nối rồi gửi')}
      </Button>
    </>
  );
}

/** Tin vừa bị giữ lại vì két không cho tới máy này. */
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
            {t('Cho phép máy này rồi gửi')}
          </Button>
          <IconButton
            size="sm"
            icon={X}
            label={t('Thôi, không gửi tin này')}
            onClick={() => dismissHeld(id)}
          />
        </>
      }
    >
      {t('Chưa gửi. Giá trị {name} trong két không được phép tới {host}', {
        name: barred.name,
        host: barred.host,
      })}
    </Banner>
  );
}
