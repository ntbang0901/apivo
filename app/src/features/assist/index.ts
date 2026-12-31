import { Bug, ChartColumn, CircleCheck, Compass, FlaskConical } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import type { MenuEntry } from '@/ui/Menu';
import {
  debugRequest,
  exploreApi,
  getSuccess,
  visualizeResponse,
  writeTests,
} from '../parts/agentAsk/actions';
import { aiShown } from '../parts/agentState';
import { ResponseAsk } from './ResponseAsk';
import { vietnamese } from './vietnamese';

function sendEntries(id: string): MenuEntry[] {
  if (!aiShown()) return [];
  return [
    {
      label: t('Get a successful response'),
      icon: CircleCheck,
      onSelect: () => void getSuccess(id),
    },
    {
      label: t('Visualize response'),
      icon: ChartColumn,
      onSelect: () => void visualizeResponse(id),
    },
    { label: t('Write tests'), icon: FlaskConical, onSelect: () => void writeTests(id) },
    { label: t('Debug request'), icon: Bug, onSelect: () => void debugRequest(id) },
    { label: t('Explore API capabilities'), icon: Compass, onSelect: () => void exploreApi(id) },
  ];
}

/** Buttons that hand what is on screen to an agent. */
export const assist: Feature = {
  id: 'assist',
  vietnamese,
  sendButtonMenus: [{ id: 'assist', order: 10, entries: sendEntries }],
  responseTools: [{ id: 'assist', order: 5, component: ResponseAsk }],
};
