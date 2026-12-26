import { collectionOf } from '@/state/pins';
import { activeItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { openDialog } from '@/ui/dialogs';
import { ExportDialog } from './ExportDialog';

export interface ExportRequest {
  /** Bỏ trống là cả workspace. */
  items?: string[];
  format?: string;
  /** Cho đổi qua lại giữa `items` và cả workspace, khi người dùng chưa chỉ vào phần tử nào. */
  canWiden?: boolean;
}

export function openExport(request: ExportRequest): void {
  void openDialog((close) => <ExportDialog {...request} close={() => close()} />);
}

/** Gọi từ bảng lệnh hay thanh menu: xuất collection hoặc môi trường đang mở. */
export function openExportHere(): void {
  const active = activeItem();
  const home = active ? (collectionOf(active) ?? (nodeOf(active) ? active : null)) : null;
  openExport(home ? { items: [home], canWiden: true } : {});
}
