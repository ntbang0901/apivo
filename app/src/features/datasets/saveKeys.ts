import type { KeyboardEvent } from 'react';
import { pressedKeys, useShortcut } from '@/shell/shortcuts';

/**
 * Phím lưu của app do khung này tự xử lý, vì lệnh Lưu chung chỉ biết phần tử đang mở để sửa. `save`
 * là `null` thì phím về lại lệnh chung. `others` là những phím khung này cũng tự lo.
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
