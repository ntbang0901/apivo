import type { Dialog } from '@base-ui/react/dialog';

/** `onOpenChange` của một hộp thoại đang mở. */
export const dismissing =
  (close: () => void) => (open: boolean, details: Dialog.Root.ChangeEventDetails) => {
    if (open) return;
    // Lần bấm thứ hai của cú bấm đúp vào nút mở hộp rơi trúng nền vừa hiện ra.
    if (details.reason === 'outside-press' && (details.event as MouseEvent).detail > 1) {
      details.cancel();
    } else {
      close();
    }
  };
