import { Crosshair } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { toggleJump } from './jump';
import { vietnamese } from './vietnamese';

export const jump: Feature = {
  id: 'jump',
  vietnamese,
  commands: [
    {
      id: 'app.jump',
      title: () => t('Jump anywhere with labels'),
      shortcut: 'Mod+;',
      icon: Crosshair,
      anywhere: true,
      inDialogs: true,
      menu: ['window', 320],
      run: toggleJump,
    },
  ],
};
