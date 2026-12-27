import { Info, Map as TourMap } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { english } from './english';
import { IntroHost } from './IntroHost';
import { replayIntro } from './state';
import { startTour } from './tour/state';

export const intro: Feature = {
  id: 'intro',
  english,
  hosts: [{ id: 'intro', order: 10, component: IntroHost }],
  commands: [
    {
      id: 'intro.open',
      title: () => t('Xem phần giới thiệu'),
      icon: Info,
      anywhere: true,
      menu: ['help', 90],
      run: replayIntro,
    },
    {
      id: 'intro.tour',
      title: () => t('Dạo một vòng quanh app'),
      icon: TourMap,
      anywhere: true,
      menu: ['help', 91],
      run: () => startTour(),
    },
  ],
};
