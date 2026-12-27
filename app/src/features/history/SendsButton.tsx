import { ChevronDown, History, Pin, PinOff } from 'lucide-react';
import { useEffect } from 'react';
import type { SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { formatMs } from '@/i18n/units';
import { showArea, useSidePanel } from '@/shell/areas';
import { useShortcut } from '@/shell/shortcuts';
import { recall } from '@/state/memory';
import { useSends } from '@/state/send';
import { Button, IconButton } from '@/ui/Button';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { momentOf, useToday } from '../parts/days';
import { entriesOf, keepSends } from './actions';
import { openFeed, useFeeds } from './feeds';
import { statusWords } from './SendStatus';
import styles from './SendsButton.module.css';
import { showSendOrSay, useNews, useViewing, viewingOf } from './viewing';

export const PANEL = 'sends';

export function togglePanel(): void {
  const isOpen = recall<string | null>('sidePanel', null) === PANEL;
  showArea('sidePanel', isOpen ? null : PANEL);
}

export function SendsButton({ id }: { id: string }) {
  const hasReport = useSends((state) => Boolean(state.reports[id]));
  return hasReport ? <Shown id={id} /> : <Recent id={id} />;
}

/** Cạnh một kết quả: nút mở khung, kèm giờ gửi khi đang xem lại mà không có gì khác phải nói. */
function Shown({ id }: { id: string }) {
  const [panel] = useSidePanel();
  const viewing = useViewing(id);
  const hasNews = useNews(id);
  const today = useToday();
  return (
    <>
      <IconButton
        label={t('Các lần gửi của request này')}
        icon={History}
        size="sm"
        active={panel === PANEL}
        shortcut={useShortcut('history.sends')}
        onClick={togglePanel}
      />
      {viewing && !hasNews && (
        <span className={styles.at} data-shed="2">
          {t('Gửi lúc {moment}', { moment: momentOf(viewing.opened.report.at, today) })}
        </span>
      )}
    </>
  );
}

const RECENT = 10;

/** Khi khung còn trống: chọn một lần gửi trước để xem lại. */
function Recent({ id }: { id: string }) {
  const entries = useFeeds((feeds) => feeds[id]?.entries);
  const today = useToday();
  useEffect(() => void openFeed(id, { item: id }), [id]);
  const items = (): MenuEntry[] => [
    ...(entries?.length
      ? entries.slice(0, RECENT).map((entry) => ({
          label: `${momentOf(entry.at, today)} · ${statusWords(entry)}`,
          hint: entry.elapsed === null ? undefined : formatMs(entry.elapsed),
          onSelect: () => void showSendOrSay(id, entry.id),
        }))
      : [{ label: t('Request này chưa gửi lần nào'), disabled: true, onSelect: () => {} }]),
    '-',
    { label: t('Xem các lần gửi của request này'), icon: History, onSelect: togglePanel },
  ];
  return (
    <Menu items={items}>
      <Button size="sm" variant="ghost" icon={History}>
        {t('Các lần gửi')}
        <ChevronDown size={13} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
      </Button>
    </Menu>
  );
}

export function responseEntries(id: string, { history }: SendReport): MenuEntry[] {
  if (history === null) return [];
  const [entry = viewingOf(id)?.opened.request.entry] = entriesOf([history]);
  const isKept = entry?.kept ?? false;
  return [
    {
      label: isKept ? t('Bỏ ghim lần gửi này') : t('Ghim lần gửi này trong lịch sử'),
      icon: isKept ? PinOff : Pin,
      onSelect: () => void keepSends([history], !isKept),
    },
    {
      label: t('Xem các lần gửi của request này'),
      icon: History,
      onSelect: () => showArea('sidePanel', PANEL),
    },
  ];
}
