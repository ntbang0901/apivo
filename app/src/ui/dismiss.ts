import type { Dialog } from '@base-ui/react/dialog';

/** `onOpenChange` of an open dialog. */
export const dismissing =
  (close: () => void) => (open: boolean, details: Dialog.Root.ChangeEventDetails) => {
    if (open) return;
    // The second click of a double click on the opening button lands on the backdrop just shown.
    if (details.reason === 'outside-press' && (details.event as MouseEvent).detail > 1) {
      details.cancel();
    } else {
      close();
    }
  };
