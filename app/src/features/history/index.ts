import { History, Trash2 } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { recall } from '@/state/memory';
import { useSends } from '@/state/send';
import { activeItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { clearHistory } from '../parts/history';
import { english } from './english';
import { HistoryView } from './HistoryView';
import { PANEL, responseEntries, SendsButton, togglePanel } from './SendsButton';
import { SendsPanel } from './SendsPanel';
import { ViewingNotice } from './ViewingNotice';
import { stepSend } from './viewing';

const isRequest = (id: string | null): id is string =>
  id !== null && (docOf(id)?.doc ?? nodeOf(id))?.kind === 'request';

const step = (by: 1 | -1) => {
  const id = activeItem();
  if (isRequest(id)) return stepSend(id, by);
};
const hasRequest = () => isRequest(activeItem());
const hasReport = () => (activeItem() ?? '') in useSends.getState().reports;

export const history: Feature = {
  id: 'history',
  english,
  sidebar: [
    {
      id: 'history',
      title: () => t('Lịch sử'),
      icon: History,
      order: 30,
      component: HistoryView,
    },
  ],
  sidePanels: [
    {
      id: PANEL,
      title: () => t('Các lần gửi'),
      icon: History,
      order: 30,
      accepts: (tab) => tab?.type === 'item' && isRequest(tab.id),
      component: SendsPanel,
    },
  ],
  responseNotices: [{ id: 'viewing', order: 10, component: ViewingNotice }],
  responseTools: [{ id: 'sends', order: 10, component: SendsButton }],
  responseMenus: [{ id: 'history', order: 90, entries: responseEntries }],
  commands: [
    {
      id: 'view.history',
      title: () => t('Mở lịch sử'),
      shortcut: 'Mod+Shift+H',
      icon: History,
      menu: ['view', 310],
      run: () =>
        showArea(
          'sidebar',
          recall<string | null>('sidebar', 'collections') === 'history' ? null : 'history',
        ),
    },
    {
      id: 'history.sends',
      title: () => t('Xem các lần gửi của request này'),
      icon: History,
      enabled: hasRequest,
      menu: ['request', 400],
      run: togglePanel,
    },
    {
      id: 'history.older',
      title: () => t('Xem lần gửi cũ hơn'),
      shortcut: 'Mod+Alt+[',
      enabled: hasRequest,
      menu: ['request', 410],
      run: () => step(1),
    },
    {
      id: 'history.newer',
      title: () => t('Xem lần gửi mới hơn'),
      shortcut: 'Mod+Alt+]',
      enabled: hasReport,
      menu: ['request', 420],
      run: () => step(-1),
    },
    {
      id: 'history.clear',
      title: () => t('Xóa lịch sử gửi'),
      icon: Trash2,
      run: () => clearHistory(),
    },
  ],
};
