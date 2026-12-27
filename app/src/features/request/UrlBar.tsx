import { ChevronDown, Download, SendHorizontal } from 'lucide-react';
import { type CSSProperties, type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { type Spot, VariableField } from '@/editor/VariableField';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { openPlace } from '@/shell/openPlace';
import { pressedKeys, useShortcut } from '@/shell/shortcuts';
import { editDoc, useDoc } from '@/state/docs';
import { useEnvironment } from '@/state/environments';
import { useParent } from '@/state/inherited';
import { sendRequest, stopSend, useSends } from '@/state/send';
import { useActiveEnvironment, useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import { useSlow } from '@/ui/delay';
import { namedOr } from '@/ui/ItemName';
import { Menu } from '@/ui/Menu';
import { ProgressBar } from '@/ui/ProgressBar';
import { toast, toastError } from '@/ui/toast';
import { MethodMenu } from '../parts/MethodMenu';
import { pathSpots, readUrl, showUrl } from '../parts/url';
import { useAddressOffers } from './addressOffers';
import { isCurl, isJustOpened, pasteCurl } from './curl';
import { elapsed } from './elapsed';
import { undoFill } from './fill';
import { hostVariable } from './hostVariable';
import { otherKinds } from './otherKinds';
import { recallPaths } from './pathMemory';
import { ReplaceHost } from './ReplaceHost';
import { fileNameFor } from './save';
import styles from './UrlBar.module.css';

/** Method, địa chỉ và nút gửi. */
export function UrlBar({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const variables = useVariables(useParent(id));
  const sending = useSends((state) => state.sending[id]);
  const { offers, ask } = useAddressOffers(id);
  /** Gửi xong ngay thì nút không kịp đổi thành Hủy rồi đổi lại. */
  const isSlow = useSlow(sending !== undefined);
  /** Dán xong là có đủ địa chỉ rồi, danh sách gợi ý chỉ che mất phần bên dưới. */
  const pasted = useRef(false);
  if (!doc) return null;

  const change = (text: string) => {
    ask(pasted.current ? null : text);
    pasted.current = false;
    editDoc<'request'>(id, (now) => {
      const next = readUrl(text, now);
      return { ...next, pathParams: recallPaths(id, now.pathParams, next.pathParams) };
    });
  };
  const address = showUrl(doc);
  const host = hostVariable(address, variables);
  const paths = pathSpots(address).map(({ name, from, to }) => {
    const row = doc.pathParams.findIndex((one) => one.name === name);
    const tone: Spot['tone'] = doc.pathParams[row]?.value ? 'known' : 'unknown';
    return { from, to, row, tone };
  });
  const spots: Spot[] = host
    ? [{ from: 0, to: host.value.length, tone: 'suggest' }, ...paths]
    : paths;
  /** Bấm vào `:tên` trong địa chỉ là tới ô giá trị của nó. */
  const toValue = ({ from }: { from: number }) => {
    const spot = paths.find((one) => one.from === from);
    if (!spot || spot.row < 0) return;
    const to = doc.pathParams[spot.row]?.value?.length ?? 0;
    void openPlace(id, { pointer: `/pathParams/${spot.row}/value`, from: 0, to });
  };
  const paste = (text: string, input: HTMLTextAreaElement) => {
    pasted.current = true;
    if (!isCurl(text)) return false;
    void pasteCurl(id, text, input).finally(() => {
      pasted.current = false;
    });
    return true;
  };
  const undo = (event: KeyboardEvent) => {
    pasted.current = false;
    if (pressedKeys(event.nativeEvent) === 'Mod+Z' && undoFill(id)) event.preventDefault();
  };
  return (
    <div className={styles.bar}>
      <div className={styles.address} data-address>
        <MethodMenu
          method={doc.method}
          onChange={(method) => editDoc<'request'>(id, { method })}
          more={() => otherKinds(id)}
        />
        <VariableField
          plain
          size="lg"
          label={t('Địa chỉ')}
          place="/url"
          placeholder={t('Gõ URL hoặc dán lệnh cURL')}
          value={address}
          spots={spots}
          onSpot={toValue}
          onChange={change}
          onPasteText={paste}
          onKeyDown={undo}
          variables={variables}
          offers={offers}
          autoFocus={!doc.url || isJustOpened(id)}
          onEnter={() => void send(id)}
          className={styles.url}
        />
        {host && <ReplaceHost id={id} url={address} host={host} busy={sending !== undefined} />}
        <span className={styles.progress}>
          <ProgressBar busy={sending !== undefined} />
        </span>
      </div>
      <div className={styles.action}>
        {/* Nút Gửi vẫn giữ chỗ trong lúc gửi, để ô địa chỉ không đổi bề rộng. */}
        <div className={styles.place} inert={isSlow} aria-hidden={isSlow || undefined}>
          <Send id={id} />
        </div>
        {sending && isSlow && <Cancel id={id} startedAt={sending.startedAt} />}
      </div>
    </div>
  );
}

/** Ô địa chỉ của khung đang dùng. */
export function focusAddress(): void {
  document.querySelector<HTMLElement>('[data-tabset-active] [data-address] textarea')?.focus();
}

export async function send(id: string): Promise<void> {
  try {
    await sendRequest(id);
  } catch (error) {
    toastError(t('Chưa gửi được'), error);
  }
}

export async function cancel(id: string): Promise<void> {
  try {
    await stopSend(id);
  } catch (error) {
    toastError(t('Chưa hủy được'), error);
  }
}

export async function sendAndSave(id: string): Promise<void> {
  try {
    const report = await sendRequest(id);
    if (!report?.response) return;
    const path = await platform.pickSavePath({
      title: t('Lưu response'),
      name: fileNameFor(report),
    });
    if (!path) return;
    await call('response.save', { id: report.id, path });
    toast(t('Đã lưu response'), { kind: 'ok', description: path });
  } catch (error) {
    toastError(t('Chưa lưu được response'), error);
  }
}

function Send({ id }: { id: string }) {
  const keys = useShortcut('request.send');
  const saveKeys = useShortcut('request.sendAndSave');
  const environment = useEnvironment(useActiveEnvironment());
  const real = environment?.careful ? environment : null;
  return (
    <div
      className={styles.send}
      data-careful={real ? true : undefined}
      style={real?.color ? ({ '--careful': real.color } as CSSProperties) : undefined}
      title={
        real ? t('Đang dùng môi trường thật: {name}', { name: namedOr(real.name) }) : undefined
      }
    >
      <Button
        variant="primary"
        shortcut={keys}
        onClick={() => {
          // Nút Hủy hiện trễ một chút, nên cú bấm thứ hai của bấm đúp rơi vào đây.
          if (!useSends.getState().sending[id]) void send(id);
        }}
      >
        {t('Gửi')}
      </Button>
      <Menu
        align="end"
        items={[
          { label: t('Gửi'), icon: SendHorizontal, shortcut: keys, onSelect: () => void send(id) },
          {
            label: t('Gửi rồi lưu response thành file…'),
            icon: Download,
            shortcut: saveKeys,
            onSelect: () => void sendAndSave(id),
          },
        ]}
      >
        <Button variant="primary" aria-label={t('Cách gửi khác')} className={styles.more}>
          <ChevronDown size={14} aria-hidden />
        </Button>
      </Menu>
    </div>
  );
}

function Cancel({ id, startedAt }: { id: string; startedAt: number }) {
  const [now, setNow] = useState(startedAt);
  const isReceiving = useSends((state) => state.receiving[id]?.done === false);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 100);
    return () => clearInterval(timer);
  }, []);
  return (
    <Button
      shortcut={useShortcut('request.cancel')}
      onClick={() => void cancel(id)}
      className={styles.cancel}
    >
      {isReceiving ? t('Dừng nhận') : t('Hủy')}
      {/* Đang nhận thì chữ trên nút đã dài, và khung response đang đếm. */}
      {!isReceiving && <span className={styles.elapsed}>{elapsed(now - startedAt)}</span>}
    </Button>
  );
}
