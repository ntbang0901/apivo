import { Bot, CircleStop, PlugZap } from 'lucide-react';
import { createElement } from 'react';
import { askInTurn } from '@/features/parts/askInTurn';
import { useChatAsks } from '@/features/parts/chatAsks';
import { t } from '@/i18n';
import { toggleView } from '@/shell/areas';
import type { Feature } from '@/shell/registry';
import { openSettings } from '@/state/settingsPage';
import { agentsOn, useAgents, useAgentsOn } from '../parts/agentState';
import { Activity } from './Activity';
import { AgentAsk, AgentAskInline } from './AgentAsk';
import { AgentMark, AgentStatus, SealedNotice } from './parts';
import { vietnamese } from './vietnamese';
import { stopAgents } from './working';

askInTurn('agent', ({ about }, reply) =>
  about.type === 'agent' ? createElement(AgentAsk, { about, reply }) : null,
);
useChatAsks.setState({ View: AgentAskInline });

export const agent: Feature = {
  id: 'agent',
  vietnamese,
  drawers: [
    {
      id: 'agent',
      title: () => t('Agent activity'),
      icon: Bot,
      order: 40,
      component: Activity,
      useShown: useAgentsOn,
    },
  ],
  status: [
    {
      id: 'agent',
      title: () => t('Agent activity'),
      side: 'left',
      // Last on this side: it comes and goes, and changes width with what the agent does.
      order: 900,
      component: AgentStatus,
    },
  ],
  itemMarks: [{ id: 'agent', order: 10, component: AgentMark }],
  editorNotices: [{ id: 'agent.sealed', order: 20, component: SealedNotice }],
  commands: [
    {
      id: 'view.agentActivity',
      title: () => t('Open agent activity'),
      icon: Bot,
      menu: ['view', 240],
      enabled: agentsOn,
      run: () => toggleView('drawer', 'agent'),
    },
    {
      id: 'agent.connect',
      title: () => t('Connect an agent…'),
      icon: PlugZap,
      menu: ['view', 241],
      enabled: agentsOn,
      run: () => openSettings('agents'),
    },
    {
      id: 'agent.stop',
      title: () => t('Stop all agents'),
      icon: CircleStop,
      enabled: () => agentsOn() && useAgents.getState().working.length > 0,
      run: () => stopAgents(),
    },
  ],
};
