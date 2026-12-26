import type { SendSettings, SocketConnection } from '@/engine/api';
import { SettingsEditor } from '@/features/parts/SettingsEditor';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { useLevels } from '@/state/inherited';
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
  'encodeUrl',
  'useCookies',
];

export function showSetting(key: keyof SocketConnection): void {
  const field = `[data-tabset-active] [data-socket-setting="${key}"] input`;
  // Mục Cài đặt có thể vừa được mở, ô chưa kịp vẽ ra.
  setTimeout(() => document.querySelector<HTMLInputElement>(field)?.focus(), 50);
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
        <div data-socket-setting="protocols">
          <TextField
            label="Subprotocol"
            hint={t('Cách nhau bằng dấu phẩy. Server chọn một trong số này.')}
            mono
            value={connection.protocols.join(', ')}
            onChange={(text) => change({ protocols: split(text) })}
          />
        </div>
        <div className={styles.numbers}>
          <div data-socket-setting="reconnectAttempts">
            <NumberField
              label={t('Số lần nối lại khi đứt')}
              value={connection.reconnectAttempts}
              placeholder="0"
              onChange={(reconnectAttempts) => change({ reconnectAttempts })}
            />
          </div>
          <div data-socket-setting="reconnectIntervalMs">
            <NumberField
              label={t('Đợi giữa hai lần')}
              unit="ms"
              value={connection.reconnectIntervalMs}
              placeholder="5000"
              onChange={(reconnectIntervalMs) => change({ reconnectIntervalMs })}
            />
          </div>
          <div data-socket-setting="maxMessageMb">
            <NumberField
              label={t('Cỡ tin lớn nhất')}
              hint={t('0 là mọi cỡ.')}
              unit="MB"
              value={connection.maxMessageMb}
              placeholder="64"
              onChange={(maxMessageMb) => change({ maxMessageMb })}
            />
          </div>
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
