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
import { HistoryView } from './HistoryView';
import { LastSend, useHasLast } from './LastSend';
import { worksFor } from './menu';
import { useResending } from './resend';
import { PANEL, responseEntries, SendsButton, togglePanel } from './SendsButton';
import { SendsPanel } from './SendsPanel';
import { ViewingNotice } from './ViewingNotice';
import { vietnamese } from './vietnamese';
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
  vietnamese,
  sidebar: [
    {
      id: 'history',
      title: () => t('History'),
      icon: History,
      order: 20,
      place: 'tab',
      component: HistoryView,
    },
  ],
  sidePanels: [
    {
      id: PANEL,
      title: () => t('Sends'),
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
      title: () => t('Open history'),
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
      title: () => t("View this request's sends"),
      icon: History,
      enabled: hasRequest,
      menu: ['request', 400],
      run: togglePanel,
    },
    {
      id: 'history.older',
      title: () => t('View the older send'),
      shortcut: 'Mod+Alt+[',
      enabled: hasRequest,
      menu: ['request', 410],
      run: () => step(1),
    },
    {
      id: 'history.newer',
      title: () => t('View the newer send'),
      shortcut: 'Mod+Alt+]',
      enabled: hasReport,
      menu: ['request', 420],
      run: () => step(-1),
    },
    {
      id: 'history.resend',
      title: () => t('Send the selected history entries again'),
      icon: RotateCw,
      enabled: () => targets().length > 0 && !useResending.getState().now,
      run: () => work('resend'),
    },
    {
      id: 'history.save',
      title: () => t('Save the selected history entries to a collection…'),
      icon: FolderDown,
      enabled: () => targets().length > 0,
      run: () => work('save'),
    },
    {
      id: 'history.keep',
      title: () => t('Pin or unpin the selected history entries'),
      icon: Pin,
      enabled: () => targets().length > 0,
      run: () => work('keep'),
    },
    {
      id: 'history.clear',
      title: () => t('Clear send history'),
      icon: Trash2,
      run: () => clearHistory(),
    },
  ],
};
