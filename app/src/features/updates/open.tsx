import { openDialog } from '@/ui/dialogs';
import { checkForUpdate, isSeen } from './state';
import { UpdateDialog } from './UpdateDialog';

/**
 * Opens the update dialog. Not when that panel is already viewed on the About page, to avoid showing it
 * twice.
 */
export function openUpdate(): void {
  if (isSeen()) return;
  void openDialog((close) => <UpdateDialog onClose={() => close()} />);
}

/** The user pressed it, so every result is said, even nothing new. */
export function askForUpdate(): void {
  openUpdate();
  void checkForUpdate();
}
