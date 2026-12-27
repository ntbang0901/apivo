import { Braces, Variable } from 'lucide-react';
import { focusedText } from '@/editor/focused';
import { provideTools } from '@/editor/tools';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { english } from './english';
import { extract } from './extract';
import { openVariable } from './open';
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
  english,
  textActions: [
    { id: 'variable', order: 10, title: () => t('Lưu vào biến…'), icon: Variable, run: extract },
  ],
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
    {
      id: 'variable.extract',
      title: () => t('Tạo biến từ chữ đang chọn'),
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
