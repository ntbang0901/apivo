import { ChevronDown, Download } from 'lucide-react';
import { type CSSProperties, type KeyboardEvent, useEffect, useRef, useState } from 'react';
import { type Spot, VariableField } from '@/editor/VariableField';
import { call } from '@/engine/client';
import { t } from '@/i18n';
import { platform } from '@/platform';
import { openPlace } from '@/shell/openPlace';
import { contributions } from '@/shell/registry';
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

/** Method, address and send button. */
export function UrlBar({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const variables = useVariables(useParent(id));
  const sending = useSends((state) => state.sending[id]);
  const { offers, ask } = useAddressOffers(id);
  /** A send finishing at once does not flip the button to Cancel and back. */
  const isSlow = useSlow(sending !== undefined);
  /** A paste already has the full address; the suggestion list would only cover what is below. */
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
  /** Clicking a `:name` in the address goes to its value field. */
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
          label={t('URL')}
          place="/url"
          placeholder={t('Type a URL or paste a cURL command')}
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
      </div>
      <div className={styles.action}>
        {/* The Send button keeps its room while sending, so the address bar keeps its width. */}
        <div className={styles.place} inert={isSlow} aria-hidden={isSlow || undefined}>
          <Send id={id} />
        </div>
        {sending && isSlow && <Cancel id={id} startedAt={sending.startedAt} />}
      </div>
    </div>
  );
}

/** The address bar of the pane in use. */
export function focusAddress(): void {
  document.querySelector<HTMLElement>('[data-tabset-active] [data-address] textarea')?.focus();
}

export async function send(id: string): Promise<void> {
  try {
    await sendRequest(id);
  } catch (error) {
    toastError(t("Couldn't send"), error);
  }
}

export async function cancel(id: string): Promise<void> {
  try {
    await stopSend(id);
  } catch (error) {
    toastError(t("Couldn't cancel"), error);
  }
}

export async function sendAndSave(id: string): Promise<void> {
  try {
    const report = await sendRequest(id);
    if (!report?.response) return;
    const path = await platform.pickSavePath({
      title: t('Save response'),
      name: fileNameFor(report),
    });
    if (!path) return;
    await call('response.save', { id: report.id, path });
    toast(t('Response saved'), { kind: 'ok', description: path });
  } catch (error) {
    toastError(t("Couldn't save the response"), error);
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
        real ? t('Using a production environment: {name}', { name: namedOr(real.name) }) : undefined
      }
    >
      <Button
        variant="primary"
        shortcut={keys}
        onClick={() => {
          // The Cancel button appears a little late, so the second click of a double click lands here.
          if (!useSends.getState().sending[id]) void send(id);
        }}
      >
        {t('Send')}
      </Button>
      <Menu
        align="end"
        items={() => {
          const offered = contributions('sendButtonMenus').flatMap(({ entries }) => entries(id));
          return [
            ...offered,
            offered.length > 0 && '-',
            {
              label: t('Send and save the response to a file…'),
              icon: Download,
              shortcut: saveKeys,
              onSelect: () => void sendAndSave(id),
            },
          ];
        }}
      >
        <Button variant="primary" aria-label={t('Other ways to send')} className={styles.more}>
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
      {isReceiving ? t('Stop receiving') : t('Cancel')}
      {/* While receiving, the button text is already long, and the response pane is counting. */}
      {!isReceiving && <span className={styles.elapsed}>{elapsed(now - startedAt)}</span>}
    </Button>
  );
}
