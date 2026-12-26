import { openDialog } from '@/ui/dialogs';
import { ImportDialog } from './ImportDialog';
import { addFiles, addSources, begin, type Page, useImport } from './state';

export const isImportOpen = (): boolean => useImport.getState().id !== null;

export function openImport(options: { place?: string; page?: Page } = {}): void {
  if (isImportOpen()) return;
  begin(options);
  void openDialog<void>((close) => <ImportDialog close={close} />);
}

/** Mở lại danh sách những chỗ cần để ý của lần nhập vừa xong. */
export const openReview = (): void => openImport({ page: 'done' });

/** Mở hộp nhập rồi xem trước luôn chữ đã dán ở nơi khác. */
export function importText(text: string): void {
  openImport();
  // Quay lại bước đầu thì vẫn thấy chữ đó.
  useImport.setState({ text });
  void addSources([{ type: 'text', text }]);
}

/** Thả file vào bất cứ đâu: mở hộp nhập nếu chưa mở, rồi đọc luôn. */
export function takeFiles(data: DataTransfer): void {
  // Lần nhập trước đã xong thì đây là một lần nhập mới, không thêm vào lần cũ.
  if (useImport.getState().page === 'done') begin();
  openImport();
  void addFiles(data);
}
