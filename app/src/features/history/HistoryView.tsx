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

/** Từ ô tìm bấm mũi tên xuống là vào danh sách. */
function enterList(event: KeyboardEvent): void {
  if (event.key !== 'ArrowDown' || event.nativeEvent.isComposing) return;
  const list = document.getElementById(LIST);
  if (!list) return;
  event.preventDefault();
  list.focus();
  const [first] = feedOf(EVERYTHING)?.entries ?? [];
  if (first && useHistoryView.getState().cursor === null) select([first.id]);
}

/** Mục Lịch sử trong thanh bên: mọi lần gửi của workspace, mới nhất ở trên. */
export function HistoryView() {
  const text = useHistoryView((state) => state.filter.text);
  const workspace = useSession((state) => state.workspace?.id);
  const [focuses] = useState(takeFocus);
  // biome-ignore lint/correctness/useExhaustiveDependencies: sang workspace khác thì phải đọc lại
  useEffect(showHistory, [workspace]);
  return (
    <SidebarFrame
      title={t('Lịch sử')}
      actions={
        <>
          <FilterMenu />
          <Menu
            align="end"
            items={[
              {
                label: t('Cài đặt lịch sử'),
                icon: Settings,
                onSelect: () => openSettings('history'),
              },
              '-',
              {
                label: t('Xóa hết…'),
                icon: Trash2,
                danger: true,
                onSelect: () => void clearHistory(),
              },
            ]}
          >
            <IconButton label={t('Việc khác với lịch sử')} icon={MoreHorizontal} size="sm" />
          </Menu>
        </>
      }
      filter={
        <SearchField
          label={t('Tìm theo tên, địa chỉ')}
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
        title={t('Chưa đọc được lịch sử')}
        actions={<Button onClick={() => void refreshFeed(EVERYTHING)}>{t('Thử lại')}</Button>}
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
                {t('Bật§nút bấm')}
              </Button>
            }
          >
            {t('Lịch sử đang tắt, lần gửi mới không được ghi lại.')}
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
        title={t('Không có lần gửi nào khớp')}
        actions={<Button onClick={clearFilter}>{t('Bỏ lọc')}</Button>}
      />
    );
  }
  if (!isOn) return <HistoryOff />;
  return (
    <EmptyState icon={History} title={t('Chưa gửi request nào')}>
      {t('Mỗi lần gửi sẽ hiện ở đây, kèm response, để xem và gửi lại khi cần.')}
    </EmptyState>
  );
}
