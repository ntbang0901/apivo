import { History, MoreHorizontal, SearchX, Settings, Trash2 } from 'lucide-react';
import { useEffect } from 'react';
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
import { EVERYTHING, refreshFeed, useFeeds } from './feeds';
import { HistoryList } from './HistoryList';
import { HistoryOff, startRecording, useIsRecording } from './HistoryOff';
import { ResendingBar, SelectionBar } from './SelectionBar';
import { changeFilter, clearFilter, isFiltering, showHistory, useHistoryView } from './view';

/** Mục Lịch sử trong thanh bên: mọi lần gửi của workspace, mới nhất ở trên. */
export function HistoryView() {
  const text = useHistoryView((state) => state.filter.text);
  const workspace = useSession((state) => state.workspace?.id);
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
          onChange={(next) => changeFilter({ text: next })}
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
                {t('Bật')}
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
