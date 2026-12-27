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

/** Loại, địa chỉ, method và nút gọi. */
export function AddressBar({ id }: { id: string }) {
  const url = useDoc<'grpc'>(id)?.url;
  const variables = useVariables(useParent(id));
  const view = useDefinitions((all) => all[id]?.view);
  const isRunning = useCalls((state) => id in state.running);
  /** Chỉ hỏi server khi người dùng đã gõ gì đó rồi rời ô. */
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
        {/* biome-ignore lint/a11y/noStaticElementInteractions: chỉ nghe ô nhập bên trong mất con trỏ */}
        <div
          className={styles.url}
          onBlur={(event) => {
            if (!event.currentTarget.contains(event.relatedTarget) && url.trim()) leave();
          }}
        >
          <VariableField
            plain
            size="lg"
            label={t('Địa chỉ')}
            place="/url"
            placeholder={t('Máy và cổng của server, ví dụ localhost:50051')}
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
