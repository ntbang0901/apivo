import { MessageSquarePlus, Sparkles } from 'lucide-react';
import { t } from '@/i18n';
import { showArea, toggleView } from '@/shell/areas';
import { focusEditor } from '@/shell/regions';
import type { Feature } from '@/shell/registry';
import { agentsOn } from '../parts/agentState';
import './away';
import { ChatPanel } from './ChatPanel';
import { show, wantField } from './store';
import { vietnamese } from './vietnamese';

export const chat: Feature = {
  id: 'chat',
  vietnamese,
  sidePanels: [
    {
      id: 'chat',
      title: () => t('AI chat'),
      icon: Sparkles,
      order: 1,
      anywhere: true,
      accepts: agentsOn,
      component: ChatPanel,
    },
  ],
  commands: [
    {
      id: 'view.agentChat',
      title: () => t('Open AI chat'),
      icon: Sparkles,
      shortcut: 'Mod+Alt+I',
      menu: ['view', 239],
      enabled: agentsOn,
      run: () => {
        const isOpen = document.querySelector('[data-chat-panel]') !== null;
        toggleView('sidePanel', 'chat');
        if (!isOpen) wantField();
        // The panel took the keyboard with it.
        else requestAnimationFrame(() => document.activeElement === document.body && focusEditor());
      },
    },
    {
      id: 'chat.new',
      title: () => t('New AI chat'),
      icon: MessageSquarePlus,
      enabled: agentsOn,
      run: () => {
        showArea('sidePanel', 'chat');
        show(null);
        wantField();
      },
    },
  ],
};
