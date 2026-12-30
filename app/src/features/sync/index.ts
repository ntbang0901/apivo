import { CloudUpload, KeyRound, ListChecks, RefreshCw, Server } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { addLinkHandler, SCHEMES } from '@/state/links';
import { openSyncView, syncNow } from './actions';
import { openConnect } from './ConnectDialog';
import { openQuestions } from './QuestionDialog';
import { QuestionNotice } from './QuestionNotice';
import { openReset, serverOfReset } from './resetLink';
import { listenRow, ServerPage } from './ServerPage';
import { SyncStatus } from './SyncStatus';
import { SyncView } from './SyncView';
import { isLinked, useSync, watchSync } from './state';
import { vietnamese } from './vietnamese';

watchSync();

/** The invite link the server owner hands out. */
const INVITE = new RegExp(`^<?${SCHEMES}://server\\b`, 'i');
const invite = (text: string) => text.trim().replace(/^<|>$/g, '');

addLinkHandler(INVITE, (text) => void openConnect(invite(text)));

const linked = () => isLinked(useSync.getState().state);
const questions = () => useSync.getState().state?.questions ?? 0;

export const sync: Feature = {
  id: 'sync',
  vietnamese,
  sidebar: [
    {
      id: 'sync',
      title: () => t('Sync'),
      icon: CloudUpload,
      order: 40,
      place: 'tab',
      component: SyncView,
    },
  ],
  status: [{ id: 'sync', title: () => t('Sync'), side: 'left', order: 16, component: SyncStatus }],
  workspaceMenus: [
    {
      id: 'sync',
      order: 10,
      entries: (current) => {
        if (!current) return [];
        return linked()
          ? [{ label: t('Open Sync'), icon: CloudUpload, onSelect: openSyncView }]
          : [{ label: t('Sync with a server…'), icon: CloudUpload, onSelect: () => openConnect() }];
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
              title: t('Sync with this server'),
              detail: invite(text),
              icon: CloudUpload,
              action: t('Open'),
              first: true,
              run: () => openConnect(invite(text)),
            }
          : null,
    },
    {
      id: 'sync.reset',
      order: 41,
      read: (text) => {
        const detail = serverOfReset(text);
        return detail
          ? {
              title: t('Choose a new password'),
              detail,
              icon: KeyRound,
              action: t('Open'),
              first: true,
              run: () => openReset(text),
            }
          : null;
      },
    },
  ],
  commands: [
    {
      id: 'sync.connect',
      title: () => t('Sync with a server…'),
      icon: CloudUpload,
      menu: ['file', 150],
      anywhere: true,
      run: () => openConnect(),
    },
    {
      id: 'sync.now',
      title: () => t('Sync now'),
      icon: RefreshCw,
      shortcut: 'Mod+Alt+Y',
      menu: ['file', 151],
      enabled: linked,
      run: syncNow,
    },
    {
      id: 'sync.questions',
      title: () => t('Resolve conflicts'),
      icon: ListChecks,
      enabled: () => questions() > 0,
      run: () => openQuestions(),
    },
    {
      id: 'view.sync',
      title: () => t('Open Sync'),
      icon: CloudUpload,
      menu: ['view', 307],
      run: openSyncView,
    },
  ],
};
