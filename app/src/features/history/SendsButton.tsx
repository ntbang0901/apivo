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

/**
 * Beside a result: the button that opens the panel, with the send time when reviewing and nothing else to
 * say.
 */
function Shown({ id }: { id: string }) {
  const [panel] = useSidePanel();
  const viewing = useViewing(id);
  const hasNews = useNews(id);
  const today = useToday();
  return (
    <>
      <IconButton
        label={t("This request's sends")}
        icon={History}
        size="sm"
        active={panel === PANEL}
        shortcut={useShortcut('history.sends')}
        onClick={togglePanel}
      />
      {viewing && !hasNews && (
        <span className={styles.at} data-shed="2">
          {t('Sent {moment}', { moment: momentOf(viewing.opened.report.at, today) })}
        </span>
      )}
    </>
  );
}

const RECENT = 10;

/** While the pane is empty: choose an earlier send to view. */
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
      : [{ label: t("This request hasn't been sent yet"), disabled: true, onSelect: () => {} }]),
    '-',
    { label: t("View this request's sends"), icon: History, onSelect: togglePanel },
  ];
  return (
    <Menu items={items}>
      <Button size="sm" variant="ghost" icon={History}>
        {t('Sends')}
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
      label: isKept ? t('Unpin this send') : t('Pin this send in history'),
      icon: isKept ? PinOff : Pin,
      onSelect: () => void keepSends([history], !isKept),
    },
    {
      label: t("View this request's sends"),
      icon: History,
      onSelect: () => showArea('sidePanel', PANEL),
    },
  ];
}
