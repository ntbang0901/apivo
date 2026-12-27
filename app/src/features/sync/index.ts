import { CloudUpload, ListChecks, RefreshCw, Server } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { addLinkHandler } from '@/state/links';
import { openSyncView, syncNow } from './actions';
import { openConnect } from './ConnectDialog';
import { english } from './english';
import { openQuestions } from './QuestionDialog';
import { QuestionNotice } from './QuestionNotice';
import { listenRow, ServerPage } from './ServerPage';
import { SyncStatus } from './SyncStatus';
import { SyncView } from './SyncView';
import { isLinked, useSync, watchSync } from './state';

watchSync();

/** Link mời mà chủ server đưa. */
const INVITE = /^<?s1post:\/\/server\b/i;
const invite = (text: string) => text.trim().replace(/^<|>$/g, '');

addLinkHandler(INVITE, (text) => void openConnect(invite(text)));

const linked = () => isLinked(useSync.getState().state);
const questions = () => useSync.getState().state?.questions ?? 0;

export const sync: Feature = {
  id: 'sync',
  english,
  sidebar: [
    {
      id: 'sync',
      title: () => t('Đồng bộ'),
      icon: CloudUpload,
      order: 40,
      place: 'tab',
      component: SyncView,
    },
  ],
  status: [
    { id: 'sync', title: () => t('Đồng bộ'), side: 'left', order: 16, component: SyncStatus },
  ],
  workspaceMenus: [
    {
      id: 'sync',
      order: 10,
      entries: (current) => {
        if (!current) return [];
        return linked()
          ? [{ label: t('Mở mục Đồng bộ'), icon: CloudUpload, onSelect: openSyncView }]
          : [{ label: t('Đồng bộ với server…'), icon: CloudUpload, onSelect: () => openConnect() }];
      },
    },
  ],
  editorNotices: [{ id: 'sync.question', order: 10, component: QuestionNotice }],
  settings: [
    {
      id: 'server',
      title: () => 'Server',
      icon: Server,
      order: 72,
      component: ServerPage,
      rows: () => [listenRow()],
    },
  ],
  paletteReaders: [
    {
      id: 'sync.invite',
      order: 40,
      read: (text) =>
        INVITE.test(text.trim())
          ? {
              title: t('Đồng bộ với server này'),
              detail: invite(text),
              icon: CloudUpload,
              action: t('Mở'),
              first: true,
              run: () => openConnect(invite(text)),
            }
          : null,
    },
  ],
  commands: [
    {
      id: 'sync.connect',
      title: () => t('Đồng bộ với server…'),
      icon: CloudUpload,
      menu: ['file', 150],
      anywhere: true,
      run: () => openConnect(),
    },
    {
      id: 'sync.now',
      title: () => t('Đồng bộ ngay'),
      icon: RefreshCw,
      shortcut: 'Mod+Alt+Y',
      menu: ['file', 151],
      enabled: linked,
      run: syncNow,
    },
    {
      id: 'sync.questions',
      title: () => t('Xem chỗ cần chọn'),
      icon: ListChecks,
      enabled: () => questions() > 0,
      run: () => openQuestions(),
    },
    {
      id: 'view.sync',
      title: () => t('Mở mục Đồng bộ'),
      icon: CloudUpload,
      menu: ['view', 307],
      run: openSyncView,
    },
  ],
};
