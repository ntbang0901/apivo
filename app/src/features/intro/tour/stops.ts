import { t } from '@/i18n';
import { showArea } from '@/shell/areas';
import { showPane } from '@/shell/layout';

export interface Stop {
  id: string;
  title: () => string;
  about: () => string;
  /** Mở chỗ này ra nếu nó đang bị cất. */
  prepare?: () => void;
  /** `null` khi trên màn hình không có. */
  find: () => HTMLElement | null;
}

/** Tab ẩn vẫn nằm trong trang, nên chỉ lấy thứ đang thấy được. */
const visible = (selector: string): HTMLElement | null =>
  [...document.querySelectorAll<HTMLElement>(selector)].find(
    (element) => element.checkVisibility?.({ visibilityProperty: true }) ?? true,
  ) ?? null;

export const STOPS: Stop[] = [
  {
    id: 'sidebar',
    title: () => t('Thanh bên'),
    about: () =>
      t('Collection, môi trường và lịch sử nằm ở đây. Thứ bạn lưu là file trong workspace.'),
    prepare: () => showArea('sidebar', 'collections'),
    find: () => visible('[data-region="sidebar"] > *'),
  },
  {
    id: 'address',
    title: () => t('Địa chỉ và nút Gửi'),
    about: () => t('Gõ URL hoặc dán lệnh cURL rồi gửi. Params, header và body nằm ngay dưới.'),
    find: () => visible('[data-tabset-active] [data-address]')?.parentElement ?? null,
  },
  {
    id: 'environment',
    title: () => t('Môi trường'),
    about: () =>
      t('Đổi giữa dev, staging, production. Biến {{host}} lấy giá trị theo nơi đang chọn.'),
    find: () => visible('[data-tour="environment"]'),
  },
  {
    id: 'response',
    title: () => t('Response'),
    about: () => t('Trạng thái, thời gian, body và kết quả test hiện ở đây.'),
    prepare: () => showPane('both'),
    find: () => visible('[data-tabset-active] [data-half="response"]'),
  },
  {
    id: 'palette',
    title: () => t('Bảng lệnh'),
    about: () => t('Chưa biết thứ gì nằm đâu thì tìm request, lệnh và cài đặt ở đây.'),
    find: () => visible('[data-tour="palette"]'),
  },
];
