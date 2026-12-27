import { Eye, EyeOff } from 'lucide-react';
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
  host: () => t('Tên máy chủ trong URL'),
  'content-length': () => t('Số byte của body'),
  'content-type': () => t('Theo kiểu body'),
  'user-agent': () => t('Tên của app này'),
  accept: () => t('Nhận mọi loại nội dung'),
  'accept-encoding': () => t('Các kiểu nén mà app giải được'),
  connection: () => t('Giữ kết nối để gửi lần sau nhanh hơn'),
  'cache-control': () => t('Bật trong Cài đặt'),
  cookie: () => t('Từ kho cookie'),
  authorization: () => t('Từ mục Xác thực'),
};

/** Mục quyết định giá trị của một header, để đi tới đó thay vì ghi đè. */
const DECIDED_BY: Record<string, { section: string; label: () => string }> = {
  authorization: { section: 'auth', label: () => t('Mở Xác thực§header') },
  'content-type': { section: 'body', label: () => t('Mở Body') },
  'content-length': { section: 'body', label: () => t('Mở Body') },
  'cache-control': { section: 'settings', label: () => t('Mở Cài đặt') },
};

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
      {open ? t('Ẩn header tự thêm') : t('{count} header tự thêm', { count })}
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
  if (!doc) return null;
  const own = doc.settings.hiddenHeaders;
  const hidden = own.length
    ? own
    : (inheritedSetting(levels, app, 'hiddenHeaders').value as string[]);
  const toggle = (name: string, on: boolean) => {
    const key = name.toLowerCase();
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
  const off = hidden.filter(
    (name) => ![...sent, ...shadowed].some((one) => one.name.toLowerCase() === name),
  );
  const note = (header: PreviewHeader) => {
    const key = header.name.toLowerCase();
    const why = header.replaces
      ? t('Đi thay cho dòng bạn gõ ở bảng trên')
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
            {t('Mở Cookies')}
          </button>
        )}
        {!handshake(header.name) && !decided && !header.secret && key !== 'cookie' && (
          <button
            type="button"
            aria-label={t('Ghi đè {name}', { name: header.name })}
            onClick={() => override(header)}
          >
            {t('Ghi đè§header')}
          </button>
        )}
      </>
    );
  };
  const checkbox = (name: string, on: boolean) =>
    !handshake(name) && {
      toggle: {
        checked: on,
        label: on ? t('Tắt {name}', { name }) : t('Bật {name}', { name }),
        onChange: (next: boolean) => toggle(name, next),
      },
    };
  if (!sent.length && !off.length && !shadowed.length) return null;
  return (
    <div className={styles.auto}>
      <ReadTable title={t('App tự thêm khi gửi')} hideTitle aligned>
        {sent.map((header) => (
          <ReadRow
            key={header.name}
            name={header.name}
            value={header.value}
            secret={header.secret}
            note={note(header)}
            {...checkbox(header.name, true)}
          />
        ))}
        {shadowed.map(({ name, value, secret }) => (
          <ReadRow
            key={`shadowed ${name}`}
            name={name}
            value={value}
            secret={secret}
            dim
            note={
              <span title={t('Dòng của bạn ở trên được dùng')}>
                {t('Dòng của bạn ở trên được dùng')}
              </span>
            }
          />
        ))}
        {off.map((name) => (
          <ReadRow key={name} name={name} value="" faded {...checkbox(name, false)} />
        ))}
      </ReadTable>
    </div>
  );
}
