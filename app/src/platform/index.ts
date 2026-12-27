import type { ThemeChoice } from '@/engine/api';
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

/** Mục có sẵn của hệ điều hành, tự biết phải làm gì. */
export type SystemItem =
  | 'About'
  | 'Services'
  | 'Hide'
  | 'HideOthers'
  | 'ShowAll'
  | 'Quit'
  | 'Undo'
  | 'Redo'
  | 'Cut'
  | 'Copy'
  | 'Paste'
  | 'SelectAll'
  | 'Fullscreen'
  | 'Minimize'
  | 'Zoom'
  | 'BringAllToFront';

export interface MenuBarItem {
  id: string;
  label: string;
  /** Dạng `Mod+Shift+P`. */
  shortcut?: string | undefined;
  enabled: boolean;
  run: () => void;
}

export interface MenuBarMenu {
  id: string;
  title: string;
  entries: ('-' | { system: SystemItem; label: string } | MenuBarItem)[];
}

/** Một bản app mới hơn bản đang chạy. */
export interface AppNews {
  version: string;
  /** Có gì mới, viết bằng Markdown. */
  notes: string;
  /** Đã cài xong, chỉ còn chờ mở lại. */
  ready: boolean;
}

/** Lý do chưa cập nhật được. `detail` là câu của máy, chỉ để tìm hiểu thêm. */
export interface UpdateProblem {
  kind: 'offline' | 'untrusted' | 'unsupported' | 'readOnly' | 'denied' | 'busy' | 'other';
  detail: string;
}

/** Những việc phải nhờ hệ điều hành: hộp chọn file, trình duyệt, bộ nhớ tạm, thông báo. */
export interface Platform {
  /** Nút đóng và thu nhỏ của macOS nằm đè lên thanh tiêu đề của app. */
  hasTrafficLights: boolean;
  pickFolder(options: PickOptions): Promise<string | null>;
  pickFiles(options: PickOptions & { many?: boolean; types?: FileTypes[] }): Promise<string[]>;
  pickSavePath(options: PickOptions & { name: string }): Promise<string | null>;
  openExternal(url: string): Promise<void>;
  /**
   * Mở trang đăng nhập trong một cửa sổ riêng và chặn lúc nó sắp chuyển tới `callback`. Trả về cả địa chỉ
   * đó, `null` khi người dùng đóng cửa sổ. Trang bên trong không được gọi lệnh nào của app. Thiếu nghĩa
   * là nơi app chạy chưa làm được, lúc đó người dùng dán địa chỉ bằng tay.
   */
  openAuthWindow?: (page: { url: string; callback: string }) => Promise<string | null>;
  /** Mở một cửa sổ nữa với workspace ở thư mục này. Thiếu nghĩa là nơi app chạy chưa mở thêm được. */
  openWindow?: (path: string) => Promise<void>;
  /** Đóng cửa sổ này. Thiếu khi cửa sổ là của trình duyệt. */
  closeWindow?: () => void;
  /** Link `s1post://` và thư mục mà hệ điều hành đưa tới cửa sổ này. */
  arrivals?: {
    take(): Promise<string[]>;
    /** Báo là có thứ mới để lấy. */
    listen(handler: () => void): void;
  };
  /**
   * Hộp chọn file và thư mục là của hệ điều hành: nó tự hỏi trước khi đè file, và `reveal` mở được thư
   * mục thật. `false` khi người dùng tự gõ đường dẫn.
   */
  hasSystemDialogs: boolean;
  /** Mở thư mục chứa file trong Finder hoặc trình quản lý file. */
  reveal(path: string): Promise<void>;
  copy(text: string): Promise<void>;
  /** Chữ đang có trong bộ nhớ tạm. */
  paste(): Promise<string>;
  /** Phóng to thu nhỏ cả giao diện, `1` là cỡ gốc. */
  setZoom(scale: number): void;
  notify(title: string, body: string): Promise<void>;
  /** Người dùng đóng app: app chỉ tắt sau khi `save` xong. */
  onClosing(save: () => Promise<void>): void;
  /** Vẽ lại cả trang từ đầu. */
  reload(): void;
  /** Bật hoặc tắt công cụ kiểm tra trang. Thiếu khi trình duyệt đã có sẵn của nó. */
  inspect?: () => void;
  /** Mở công cụ kiểm tra để xem khung trang hiển thị. Thiếu thì không có nút đó. */
  inspectVisualizer?: () => void;
  /** Màn hình đầu tiên đã vẽ xong, giờ mới hiện cửa sổ để người dùng không thấy nó trắng. */
  ready(): void;
  /** Hiện cửa sổ khi app còn đang mở dở. Thiếu khi cửa sổ là của trình duyệt. */
  appear?: () => void;
  /** Tên của cửa sổ là tên workspace nó đang mở. */
  setTitle(workspace: string | null): void;
  /** Màu của khung cửa sổ, hộp chọn file và menu chuột phải của hệ điều hành. */
  setTheme(theme: ThemeChoice): void;
  /** App tự thay mình bằng bản mới. Thiếu khi đang chạy trong trình duyệt. */
  updates?: {
    /** `null` khi đang dùng bản mới nhất. */
    check(): Promise<AppNews | null>;
    /** Tải và cài, `onProgress` nhận số phần trăm đã tải. Hỏng thì ném ra một `UpdateProblem`. */
    install(onProgress: (percent: number) => void): Promise<void>;
    /** Lưu mọi cửa sổ, tắt app rồi mở bản mới. */
    restart(): Promise<void>;
  };
  /** Thanh menu ở cạnh trên màn hình của macOS. */
  setMenuBar(menus: MenuBarMenu[]): void;
}

export const platform: Platform = { ...browserPlatform };

export function adoptPlatform(next: Platform): void {
  Object.assign(platform, next);
}
