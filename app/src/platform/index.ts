import { browserPlatform } from './browser';

export interface PickOptions {
  title: string;
  /** Thư mục hiện ra đầu tiên. */
  start?: string | undefined;
}

export interface FileTypes {
  name: string;
  /** Đuôi file, không có dấu chấm. */
  extensions: string[];
}

/** Những việc phải nhờ hệ điều hành: hộp chọn file, trình duyệt, bộ nhớ tạm, thông báo. */
export interface Platform {
  /** Nút đóng và thu nhỏ của macOS nằm đè lên thanh tiêu đề của app. */
  hasTrafficLights: boolean;
  pickFolder(options: PickOptions): Promise<string | null>;
  pickFiles(options: PickOptions & { many?: boolean; types?: FileTypes[] }): Promise<string[]>;
  pickSavePath(options: PickOptions & { name: string }): Promise<string | null>;
  openExternal(url: string): Promise<void>;
  /** Mở thư mục chứa file trong Finder hoặc trình quản lý file. */
  reveal(path: string): Promise<void>;
  copy(text: string): Promise<void>;
  /** Phóng to thu nhỏ cả giao diện, `1` là cỡ gốc. */
  setZoom(scale: number): void;
  notify(title: string, body: string): Promise<void>;
  /** Người dùng đóng app: app chỉ tắt sau khi `save` xong. */
  onClosing(save: () => Promise<void>): void;
}

export const platform: Platform = { ...browserPlatform };

export function adoptPlatform(next: Platform): void {
  Object.assign(platform, next);
}
