import { Braces, Variable } from 'lucide-react';
import { focusedText } from '@/editor/focused';
import { provideTools } from '@/editor/tools';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { extract } from './extract';
import { openVariable } from './open';
import { vietnamese } from './vietnamese';
import './questions';
import { followRename, renameVariable, showUses } from './rename';
import { pickResponse } from './response/ResponsePicker';
import './sentAlong';

provideTools({
  open: openVariable,
  pickResponse,
  rename: renameVariable,
  renamed: followRename,
  findUses: showUses,
});

/** Những việc với một biến ở bất cứ ô chữ nào. */
export const variables: Feature = {
  id: 'variables',
  vietnamese,
  textActions: [
    {
      id: 'variable',
      order: 10,
      title: () => t('Save to variable…'),
      icon: Variable,
      run: extract,
    },
  ],
  commands: [
    {
      id: 'variable.card',
      title: () => t('View and edit the variable at the cursor'),
      shortcut: 'Alt+Enter',
      icon: Braces,
      enabled: () => Boolean(focusedText()?.variable()),
      run: () => {
        const text = focusedText();
        const place = text?.variable();
        if (place) text?.openCard(place);
      },
    },
    {
      id: 'variable.extract',
      title: () => t('Create a variable from the selection'),
      shortcut: 'Mod+Alt+E',
      icon: Variable,
      enabled: () => Boolean(focusedText()?.selected()),
      run: () => {
        const text = focusedText();
        if (text) return extract(text);
      },
    },
  ],
};
