import { Crosshair } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { english } from './english';
import { toggleJump } from './jump';

export const jump: Feature = {
  id: 'jump',
  english,
  commands: [
    {
      id: 'app.jump',
      title: () => t('Nhảy tới nơi bất kỳ bằng nhãn'),
      shortcut: 'Mod+;',
      icon: Crosshair,
      anywhere: true,
      inDialogs: true,
      menu: ['window', 320],
      run: toggleJump,
    },
  ],
};
