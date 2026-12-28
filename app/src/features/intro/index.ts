import { Info, Map as TourMap } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { IntroHost } from './IntroHost';
import { replayIntro } from './state';
import { startTour } from './tour/state';
import { vietnamese } from './vietnamese';

export const intro: Feature = {
  id: 'intro',
  vietnamese,
  hosts: [{ id: 'intro', order: 10, component: IntroHost }],
  commands: [
    {
      id: 'intro.open',
      title: () => t('Show the introduction'),
      icon: Info,
      anywhere: true,
      menu: ['help', 90],
      run: replayIntro,
    },
    {
      id: 'intro.tour',
      title: () => t('Take a tour of the app'),
      icon: TourMap,
      anywhere: true,
      menu: ['help', 91],
      run: () => startTour(),
    },
  ],
};
