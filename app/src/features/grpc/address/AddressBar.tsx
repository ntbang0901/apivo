import { useRef } from 'react';
import { VariableField } from '@/editor/VariableField';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { useParent } from '@/state/inherited';
import { useVariables } from '@/state/variables';
import { startCall, useCalls } from '../calls';
import { methodsOf, readDefinition, useDefinitions } from '../definitions';
import styles from './AddressBar.module.css';
import { CallButtons } from './CallButtons';
import { KindMenu } from './KindMenu';
import { LockButton } from './LockButton';
import { MethodPicker } from './MethodPicker';

/** Kind, address, method and call button. */
export function AddressBar({ id }: { id: string }) {
  const url = useDoc<'grpc'>(id)?.url;
  const variables = useVariables(useParent(id));
  const view = useDefinitions((all) => all[id]?.view);
  const isRunning = useCalls((state) => id in state.running);
  /** Ask the server only after the user typed something and left the field. */
  const typed = useRef(false);
  if (url === undefined) return null;
  const leave = () => {
    const known = useDefinitions.getState()[id]?.view;
    if (!typed.current && methodsOf(known).length) return;
    typed.current = false;
    void readDefinition(id, { ask: true, auto: true });
  };
  return (
    <div className={styles.bar}>
      <div className={styles.address} data-address>
        <KindMenu id={id} />
        <LockButton id={id} address={view?.address} />
        {/*
         * biome-ignore lint/a11y/noStaticElementInteractions: only listens for the inner input losing focus
         */}
        <div
          className={styles.url}
          onBlur={(event) => {
            if (!event.currentTarget.contains(event.relatedTarget) && url.trim()) leave();
          }}
        >
          <VariableField
            plain
            size="lg"
            label={t('URL')}
            place="/url"
            placeholder={t('Server host and port, for example localhost:50051')}
            value={url}
            onChange={(text) => {
              typed.current = true;
              editDoc<'grpc'>(id, { url: text });
            }}
            variables={variables}
            autoFocus={!url}
            onEnter={() => void startCall(id)}
          />
        </div>
        <MethodPicker id={id} />
        {isRunning && <div className={styles.progress} />}
      </div>
      <CallButtons id={id} />
    </div>
  );
}
