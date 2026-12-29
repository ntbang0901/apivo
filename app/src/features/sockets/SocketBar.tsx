import { ChevronDown, Plug, Square, Unplug } from 'lucide-react';
import { useState } from 'react';
import { VariableField } from '@/editor/VariableField';
import { editCommon, useCommon } from '@/features/parts/common';
import { readUrl, showUrl } from '@/features/parts/url';
import { t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { useParent } from '@/state/inherited';
import { useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import { MethodLabel } from '@/ui/Labels';
import { Menu } from '@/ui/Menu';
import { closeWithCode } from './CloseDialog';
import { connect, disconnect, ping } from './live';
import styles from './SocketBar.module.css';
import { isBusy, isOpen, useSockets } from './store';

/** The address and connect button. */
export function SocketBar({ id }: { id: string }) {
  const doc = useCommon(id);
  const variables = useVariables(useParent(id));
  const live = useSockets((state) => state.tabs[id]);
  const [isNew] = useState(() => !doc?.url);
  const keys = useShortcut('request.send');
  const stopKeys = useShortcut('request.cancel');
  if (!doc) return null;
  const busy = isBusy(live);
  const open = isOpen(live);
  return (
    <div className={styles.bar}>
      <div className={styles.address} data-address>
        <span className={styles.kind}>
          <MethodLabel method="WS" />
        </span>
        <VariableField
          plain
          size="lg"
          label={t('URL')}
          place="/url"
          placeholder={t('Type a URL, such as wss://host/path')}
          value={showUrl(doc)}
          onChange={(text) => editCommon(id, (now) => readUrl(text, now))}
          variables={variables}
          autoFocus={isNew}
          onEnter={() => void connect(id)}
          className={styles.url}
        />
      </div>
      {open ? (
        <Button icon={Unplug} onClick={() => void disconnect(id)} shortcut={stopKeys}>
          {t('Disconnect')}
        </Button>
      ) : busy ? (
        <Button icon={Square} onClick={() => void disconnect(id)} shortcut={stopKeys}>
          {t('Stop')}
        </Button>
      ) : (
        <Button variant="primary" icon={Plug} onClick={() => void connect(id)} shortcut={keys}>
          {t('Connect')}
        </Button>
      )}
      {busy && (
        <Menu
          align="end"
          items={[
            { label: t('Reconnect'), onSelect: () => void connect(id) },
            { label: t('Send ping'), disabled: !open, onSelect: () => void ping(id) },
            {
              label: t('Disconnect with a code…'),
              disabled: !open,
              onSelect: () => void closeWithCode(id),
            },
          ]}
        >
          <Button aria-label={t('More connection actions')} className={styles.more}>
            <ChevronDown size={14} aria-hidden />
          </Button>
        </Menu>
      )}
    </div>
  );
}
