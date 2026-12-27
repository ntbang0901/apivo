import { FolderDown, History, Pin, RotateCw, Trash2 } from 'lucide-react';
import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { recall } from '@/state/memory';
import { useSends } from '@/state/send';
import { activeItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { clearHistory } from '../parts/history';
import { targets } from './actions';
import { english } from './english';
import { HistoryView } from './HistoryView';
import { LastSend, useHasLast } from './LastSend';
import { worksFor } from './menu';
import { useResending } from './resend';
import { PANEL, responseEntries, SendsButton, togglePanel } from './SendsButton';
import { SendsPanel } from './SendsPanel';
import { ViewingNotice } from './ViewingNotice';
import { askForFocus } from './view';
import { stepSend } from './viewing';

const isRequest = (id: string | null): id is string =>
  id !== null && (docOf(id)?.doc ?? nodeOf(id))?.kind === 'request';

const step = (by: 1 | -1) => {
  const id = activeItem();
  if (isRequest(id)) return stepSend(id, by);
};
const hasRequest = () => isRequest(activeItem());
const hasReport = () => (activeItem() ?? '') in useSends.getState().reports;

const work = (name: 'resend' | 'save' | 'keep') => worksFor(targets())[name].onSelect();

export const history: Feature = {
  id: 'history',
  english,
  sidebar: [
    {
      id: 'history',
      title: () => t('Lịch sử'),
      icon: History,
      order: 20,
      place: 'tab',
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
  responsePlaceholders: [{ id: 'last', order: 10, useShown: useHasLast, component: LastSend }],
  responseTools: [{ id: 'sends', order: 10, side: 'left', component: SendsButton }],
  responseMenus: [{ id: 'history', order: 90, entries: responseEntries }],
  commands: [
    {
      id: 'view.history',
      title: () => t('Mở lịch sử'),
      shortcut: 'Mod+Shift+Y',
      icon: History,
      menu: ['view', 310],
      run: () => {
        const isOpen = recall<string | null>('sidebar', 'collections') === 'history';
        if (!isOpen) askForFocus();
        showArea('sidebar', isOpen ? null : 'history');
      },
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
      id: 'history.resend',
      title: () => t('Gửi lại lần gửi đang chọn'),
      icon: RotateCw,
      enabled: () => targets().length > 0 && !useResending.getState().now,
      run: () => work('resend'),
    },
    {
      id: 'history.save',
      title: () => t('Lưu lần gửi đang chọn vào collection…'),
      icon: FolderDown,
      enabled: () => targets().length > 0,
      run: () => work('save'),
    },
    {
      id: 'history.keep',
      title: () => t('Ghim hoặc bỏ ghim lần gửi đang chọn'),
      icon: Pin,
      enabled: () => targets().length > 0,
      run: () => work('keep'),
    },
    {
      id: 'history.clear',
      title: () => t('Xóa lịch sử gửi'),
      icon: Trash2,
      run: () => clearHistory(),
    },
  ],
};
