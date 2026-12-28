import { Eye, EyeOff } from 'lucide-react';
import { useEffect, useState } from 'react';
import type { PreviewHeader, PreviewView } from '@/engine/api';
import { ReadRow, ReadTable } from '@/features/parts/ReadTable';
import { t } from '@/i18n';
import { openPlace } from '@/shell/openPlace';
import { runCommand } from '@/shell/registry';
import { editDoc, useDoc } from '@/state/docs';
import { inheritedHeaders, inheritedSetting, useAppSend, useLevels } from '@/state/inherited';
import { showSection } from '@/state/sections';
import { Button } from '@/ui/Button';
import { HANDSHAKE } from './handshake';
import styles from './sections.module.css';

const WHY: Record<string, () => string> = {
  host: () => t('Host name from the URL'),
  'content-length': () => t('Size of the body in bytes'),
  'content-type': () => t('From the body type'),
  'user-agent': () => t('Name of this app'),
  accept: () => t('Accepts any content type'),
  'accept-encoding': () => t('Compression formats the app can decode'),
  connection: () => t('Keeps the connection so the next send is faster'),
  'cache-control': () => t('Turned on in Settings'),
  cookie: () => t('From the cookie jar'),
  authorization: () => t('From Authorization'),
};

/** Mục quyết định giá trị của một header, để đi tới đó thay vì ghi đè. */
const DECIDED_BY: Record<string, { section: string; label: () => string }> = {
  authorization: { section: 'auth', label: () => t('Open Authorization') },
  'content-type': { section: 'body', label: () => t('Open Body') },
  'content-length': { section: 'body', label: () => t('Open Body') },
  'cache-control': { section: 'settings', label: () => t('Open Settings') },
};

/** Thứ tự cố định, để tắt bật một dòng thì nó đứng yên một chỗ. */
const ORDER = [
  'Authorization',
  'Cookie',
  'Content-Type',
  'User-Agent',
  'Accept',
  'Cache-Control',
  'Host',
  'Accept-Encoding',
  'Connection',
  'Content-Length',
];
const placeOf = (name: string) =>
  ORDER.findIndex((one) => one.toLowerCase() === name.toLowerCase());
const rankOf = (name: string) => (placeOf(name) < 0 ? ORDER.length : placeOf(name));
/** Tên trong danh sách đã tắt được nhớ bằng chữ thường. */
const properName = (name: string) => ORDER[placeOf(name)] ?? name;

const NONE: string[] = [];
const NOTHING = { value: '', secret: false, auto: true, replaces: false, isShadowed: false };

interface ToggleProps {
  open: boolean;
  count: number;
  onToggle: () => void;
}

/** Nút cạnh tên bảng: xem hay giấu những header app tự thêm. */
export function AutoToggle({ open, count, onToggle }: ToggleProps) {
  return (
    <Button
      size="sm"
      variant="ghost"
      icon={open ? Eye : EyeOff}
      aria-expanded={open}
      onClick={onToggle}
    >
      {open ? t('Hide auto-generated headers') : t('{count} auto-generated', { count })}
    </Button>
  );
}

/** Header app tự thêm mà không dòng nào ở bảng trên đè lên. */
export function sentByApp(preview: PreviewView, given: ReadonlySet<string>): PreviewHeader[] {
  return preview.headers.filter(({ auto, name }) => auto && !given.has(name.toLowerCase()));
}

/**
 * Những header app tự thêm khi gửi, mờ, ngay dưới bảng: tắt được, ghi đè được, dòng bị dòng gõ tay đè
 * thì gạch ngang.
 */
export function AutoHeaders({ id, preview }: { id: string; preview: PreviewView }) {
  const doc = useDoc<'request'>(id);
  const levels = useLevels(id);
  const app = useAppSend();
  /** Vừa bật lại mà bản xem trước chưa kịp có: giữ dòng đó, không thì con trỏ rơi mất. */
  const [returning, setReturning] = useState(NONE);
  // biome-ignore lint/correctness/useExhaustiveDependencies: bản xem trước mới đã có đủ các dòng
  useEffect(() => setReturning(NONE), [preview]);
  if (!doc) return null;
  const own = doc.settings.hiddenHeaders;
  const hidden = own.length
    ? own
    : (inheritedSetting(levels, app, 'hiddenHeaders').value as string[]);
  const toggle = (name: string, on: boolean) => {
    const key = name.toLowerCase();
    if (on) setReturning([...returning, key]);
    const hiddenHeaders = on ? hidden.filter((one) => one !== key) : [...hidden, key];
    editDoc<'request'>(id, { settings: { ...doc.settings, hiddenHeaders } });
  };
  const override = ({ name, value }: PreviewHeader) => {
    const headers = [...doc.headers, { name, value, description: '', enabled: true }];
    editDoc<'request'>(id, { headers });
    void openPlace(id, {
      pointer: `/headers/${headers.length - 1}/value`,
      from: 0,
      to: value.length,
    });
  };
  const given = new Set(
    inheritedHeaders(levels, doc.headers).map(({ value }) => value.name.trim().toLowerCase()),
  );
  const isSocket = preview.headers.some(({ name }) => name.toLowerCase() === 'sec-websocket-key');
  const handshake = (name: string) => (isSocket ? HANDSHAKE[name.toLowerCase()] : undefined);
  const sent = sentByApp(preview, given);
  const shadowed = preview.shadowed.filter(({ name }) => !given.has(name.toLowerCase()));
  const listed = new Set([...sent, ...shadowed].map(({ name }) => name.toLowerCase()));
  const absent = [...new Set([...hidden, ...returning])].filter((name) => !listed.has(name));
  const rows = [
    ...sent.map((header) => ({ ...header, isShadowed: false })),
    ...shadowed.map((header) => ({ ...header, isShadowed: true })),
    ...absent.map((name) => ({ ...NOTHING, name: properName(name) })),
  ].sort((a, b) => rankOf(a.name) - rankOf(b.name));
  const note = (header: PreviewHeader) => {
    const key = header.name.toLowerCase();
    const why = header.replaces
      ? t('Sent instead of the row you typed above')
      : (handshake(header.name) ?? WHY[key])?.();
    const decided = DECIDED_BY[key];
    return (
      <>
        {why && <span title={why}>{why}</span>}
        {!handshake(header.name) && decided && (
          <button type="button" onClick={() => showSection('request', id, decided.section)}>
            {decided.label()}
          </button>
        )}
        {key === 'cookie' && (
          <button type="button" onClick={() => runCommand('cookies.open')}>
            {t('Open Cookies')}
          </button>
        )}
        {!handshake(header.name) && !decided && !header.secret && key !== 'cookie' && (
          <button
            type="button"
            aria-label={t('Override {name}', { name: header.name })}
            onClick={() => override(header)}
          >
            {t('Override')}
          </button>
        )}
      </>
    );
  };
  const checkbox = (name: string, on: boolean) =>
    !handshake(name) && {
      toggle: {
        checked: on,
        label: on ? t('Turn off {name}', { name }) : t('Turn on {name}', { name }),
        onChange: (next: boolean) => toggle(name, next),
      },
    };
  if (!rows.length) return null;
  return (
    <div className={styles.auto}>
      <ReadTable title={t('Added by the app when sending')} hideTitle aligned>
        {rows.map((header) => {
          const { name, value, secret, isShadowed } = header;
          const on = !hidden.includes(name.toLowerCase());
          return isShadowed ? (
            <ReadRow
              key={name}
              name={name}
              value={value}
              secret={secret}
              dim
              note={
                <span title={t('Your row above is used instead')}>
                  {t('Your row above is used instead')}
                </span>
              }
            />
          ) : (
            <ReadRow
              key={name}
              name={name}
              value={value}
              secret={secret}
              faded={!on}
              note={on && note(header)}
              {...checkbox(name, on)}
            />
          );
        })}
      </ReadTable>
    </div>
  );
}
