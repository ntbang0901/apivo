import { type ReactNode, useRef } from 'react';
import { useReveal } from '@/editor/place';
import type { SendSettings, SocketConnection } from '@/engine/api';
import { SettingsEditor } from '@/features/parts/SettingsEditor';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { useLevels } from '@/state/inherited';
import { reveal } from '@/state/reveal';
import { showSection } from '@/state/sections';
import { NumberField, TextField } from '@/ui/TextField';
import styles from './SettingsSection.module.css';

/** Những cài đặt gửi có tác dụng lúc bắt tay. */
const HANDSHAKE: readonly (keyof SendSettings)[] = [
  'timeoutMs',
  'verifyTls',
  'disabledTls',
  'ciphers',
  'followRedirects',
  'maxRedirects',
  'keepAuthorization',
  'urlRules',
  'encodeUrl',
  'useCookies',
];

/** Mở mục Cài đặt và đưa con trỏ vào đúng ô. */
export function showSetting(id: string, name: keyof SocketConnection): void {
  showSection('websocket', id, 'settings');
  reveal({ id, pointer: `/connection/${name}`, from: 0, to: 0, focus: true });
}

function Setting({ name, children }: { name: keyof SocketConnection; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  useReveal(`/connection/${name}`, () => {
    box.current?.scrollIntoView({ block: 'nearest' });
    box.current?.querySelector('input')?.focus();
  });
  return <div ref={box}>{children}</div>;
}

/** Dấu phẩy vừa gõ phải còn đó để gõ tiếp tên sau. */
const split = (text: string) => (text.trim() ? text.split(',').map((name) => name.trim()) : []);

export function SettingsSection({ id }: { id: string }) {
  const doc = useDoc<'websocket'>(id);
  const levels = useLevels(id);
  if (!doc) return null;
  const { connection } = doc;
  const change = (some: Partial<SocketConnection>) =>
    editDoc<'websocket'>(id, { connection: { ...connection, ...some } });
  return (
    <div className={styles.page}>
      <section className={styles.group}>
        <h3 className={styles.title}>WebSocket</h3>
        <Setting name="protocols">
          <TextField
            label="Subprotocol"
            hint={t('Cách nhau bằng dấu phẩy. Server chọn một trong số này.')}
            mono
            value={connection.protocols.join(', ')}
            onChange={(text) => change({ protocols: split(text) })}
          />
        </Setting>
        <div className={styles.numbers}>
          <Setting name="reconnectAttempts">
            <NumberField
              label={t('Số lần nối lại khi đứt')}
              value={connection.reconnectAttempts}
              placeholder="0"
              onChange={(reconnectAttempts) => change({ reconnectAttempts })}
            />
          </Setting>
          <Setting name="reconnectIntervalMs">
            <NumberField
              label={t('Đợi giữa hai lần')}
              unit="ms"
              value={connection.reconnectIntervalMs}
              placeholder="5000"
              onChange={(reconnectIntervalMs) => change({ reconnectIntervalMs })}
            />
          </Setting>
          <Setting name="maxMessageMb">
            <NumberField
              label={t('Cỡ tin lớn nhất')}
              hint={t('0 là mọi cỡ.')}
              unit="MB"
              value={connection.maxMessageMb}
              placeholder="64"
              onChange={(maxMessageMb) => change({ maxMessageMb })}
            />
          </Setting>
        </div>
      </section>
      <p className={styles.note}>
        {t('Chờ tối đa chỉ tính cho lúc bắt tay, và tính lại sau mỗi lần chuyển hướng.')}
      </p>
      <SettingsEditor
        settings={doc.settings}
        onChange={(settings) => editDoc<'websocket'>(id, { settings })}
        levels={levels}
        only={HANDSHAKE}
      />
    </div>
  );
}
