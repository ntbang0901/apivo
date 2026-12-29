import { History, MoreHorizontal, SearchX, Settings, Trash2 } from 'lucide-react';
import { type KeyboardEvent, useEffect, useState } from 'react';
import { t } from '@/i18n';
import { SidebarFrame } from '@/shell/SidebarFrame';
import { useSession } from '@/state/session';
import { openSettings } from '@/state/settingsPage';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner, EmptyState } from '@/ui/Notice';
import { SearchField } from '@/ui/TextField';
import { clearHistory } from '../parts/history';
import { Waiting } from '../parts/Waiting';
import { FilterLine, FilterMenu } from './FilterMenu';
import { EVERYTHING, feedOf, refreshFeed, useFeeds } from './feeds';
import { HistoryList, LIST } from './HistoryList';
import { HistoryOff, startRecording, useIsRecording } from './HistoryOff';
import { ResendingBar, SelectionBar } from './SelectionBar';
import {
  changeFilter,
  clearFilter,
  isFiltering,
  select,
  showHistory,
  takeFocus,
  useHistoryView,
} from './view';

/** Arrow down from the search box enters the list. */
function enterList(event: KeyboardEvent): void {
  if (event.key !== 'ArrowDown' || event.nativeEvent.isComposing) return;
  const list = document.getElementById(LIST);
  if (!list) return;
  event.preventDefault();
  list.focus();
  const [first] = feedOf(EVERYTHING)?.entries ?? [];
  if (first && useHistoryView.getState().cursor === null) select([first.id]);
}

/** The History section of the sidebar: every send of the workspace, newest on top. */
export function HistoryView() {
  const text = useHistoryView((state) => state.filter.text);
  const workspace = useSession((state) => state.workspace?.id);
  const [focuses] = useState(takeFocus);
  // biome-ignore lint/correctness/useExhaustiveDependencies: another workspace has to be read again
  useEffect(showHistory, [workspace]);
  return (
    <SidebarFrame
      title={t('History')}
      actions={
        <>
          <FilterMenu />
          <Menu
            align="end"
            items={[
              {
                label: t('History settings'),
                icon: Settings,
                onSelect: () => openSettings('history'),
              },
              '-',
              {
                label: t('Clear all…'),
                icon: Trash2,
                danger: true,
                onSelect: () => void clearHistory(),
              },
            ]}
          >
            <IconButton label={t('More actions for history')} icon={MoreHorizontal} size="sm" />
          </Menu>
        </>
      }
      filter={
        <SearchField
          label={t('Search by name or URL')}
          value={text}
          autoFocus={focuses}
          onChange={(next) => changeFilter({ text: next })}
          onKeyDown={enterList}
        />
      }
    >
      <FilterLine />
      <Content />
      <ResendingBar />
      <SelectionBar />
    </SidebarFrame>
  );
}

function Content() {
  const feed = useFeeds((feeds) => feeds[EVERYTHING]);
  const isOn = useIsRecording();
  const isFiltered = useHistoryView((state) => isFiltering(state.filter));
  if (!feed) return null;
  if (!feed.ready) {
    if (!feed.problem) return <Waiting />;
    return (
      <EmptyState
        title={t("Couldn't read the history")}
        actions={<Button onClick={() => void refreshFeed(EVERYTHING)}>{t('Try again')}</Button>}
      >
        <span className="selectable">{feed.problem}</span>
      </EmptyState>
    );
  }
  if (feed.entries.length) {
    return (
      <>
        {!isOn && (
          <Banner
            actions={
              <Button size="sm" onClick={startRecording}>
                {t('Turn on')}
              </Button>
            }
          >
            {t("History is off, so new sends aren't recorded.")}
          </Banner>
        )}
        <HistoryList feed={feed} />
      </>
    );
  }
  if (isFiltered) {
    return (
      <EmptyState
        icon={SearchX}
        title={t('No sends match')}
        actions={<Button onClick={clearFilter}>{t('Clear filter')}</Button>}
      />
    );
  }
  if (!isOn) return <HistoryOff />;
  return (
    <EmptyState icon={History} title={t('Nothing sent yet')}>
      {t('Every send appears here with its response, ready to review and send again.')}
    </EmptyState>
  );
}
