import { Braces } from 'lucide-react';
import { focusedText } from '@/editor/focused';
import { provideTools } from '@/editor/tools';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { english } from './english';
import { openVariable } from './open';

provideTools({ open: openVariable });

/** Những việc với một biến ở bất cứ ô chữ nào. */
export const variables: Feature = {
  id: 'variables',
  english,
  commands: [
    {
      id: 'variable.card',
      title: () => t('Xem và sửa biến ở con trỏ'),
      shortcut: 'Alt+Enter',
      icon: Braces,
      enabled: () => Boolean(focusedText()?.variable()),
      run: () => {
        const text = focusedText();
        const place = text?.variable();
        if (place) text?.openCard(place);
      },
    },
  ],
};
