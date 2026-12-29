import { openDialog } from '@/ui/dialogs';
import { ImportDialog } from './ImportDialog';
import { addFiles, begin, type Page, takeText, useImport } from './state';

export const isImportOpen = (): boolean => useImport.getState().id !== null;

export function openImport(options: { place?: string; page?: Page } = {}): void {
  if (isImportOpen()) return;
  begin(options);
  void openDialog<void>((close) => <ImportDialog close={close} />);
}

/** Reopens the list of things to check from the last import. */
export const openReview = (): void => openImport({ page: 'done' });

/** Opens the import box and previews text already pasted elsewhere. */
export function importText(text: string): void {
  openImport();
  // Going back to the first step still shows that text.
  void takeText(text);
}

/** Dropping files anywhere: opens the import box if closed, then reads at once. */
export function takeFiles(data: DataTransfer): void {
  // The previous import is finished, so this is a new one, not added to the old.
  if (useImport.getState().page === 'done') begin();
  openImport();
  void addFiles(data);
}
