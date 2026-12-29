import type { KeyboardEvent } from 'react';
import { pressedKeys, useShortcut } from '@/shell/shortcuts';

/**
 * This pane handles the app's save key itself, because the general Save command only knows the open item. A
 * `null` `save` returns the key to the general command. `others` are other keys the pane also handles.
 */
export function useSaveKeys(save: (() => void) | null, others = '') {
  const keys = useShortcut('file.save');
  return {
    'data-own-keys': [others, save && keys].filter(Boolean).join(' ') || undefined,
    onKeyDown: (event: KeyboardEvent) => {
      if (!save || !keys || pressedKeys(event) !== keys || event.nativeEvent.isComposing) return;
      event.preventDefault();
      save();
    },
  };
}
