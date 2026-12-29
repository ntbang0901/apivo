import { collectionOf } from '@/state/pins';
import { activeItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { openDialog } from '@/ui/dialogs';
import { ExportDialog } from './ExportDialog';

export interface ExportRequest {
  /** Empty means the whole workspace. */
  items?: string[];
  format?: string;
  /** Allows switching between `items` and the whole workspace when the user has not pointed at any item. */
  canWiden?: boolean;
}

export function openExport(request: ExportRequest): void {
  void openDialog((close) => <ExportDialog {...request} close={() => close()} />);
}

/** Called from the command palette or menu bar: exports the open collection or environment. */
export function openExportHere(): void {
  const active = activeItem();
  const home = active ? (collectionOf(active) ?? (nodeOf(active) ? active : null)) : null;
  openExport(home ? { items: [home], canWiden: true } : {});
}
