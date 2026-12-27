import { t } from '@/i18n';
import { showArea, useFolding } from '@/shell/areas';
import { showPane } from '@/shell/layout';

export interface Stop {
  id: string;
  title: () => string;
  about: () => string;
  /** Mở chỗ này ra nếu nó đang bị cất. Hàm trả về chạy khi rời điểm này. */
  prepare?: () => (() => void) | undefined;
  /** `null` khi trên màn hình không có. */
  find: () => HTMLElement | null;
  /** Lời chỉ đứng phía nào của chỗ đó. Hết chỗ thì tự sang phía đối diện. */
  side: 'top' | 'right' | 'bottom';
}

/** Tab ẩn vẫn nằm trong trang, nên chỉ lấy thứ đang thấy được. */
const visible = (selector: string): HTMLElement | null =>
  [...document.querySelectorAll<HTMLElement>(selector)].find(
    (element) => element.checkVisibility?.({ visibilityProperty: true }) ?? true,
  ) ?? null;

/** Trong khung đang dùng, chưa khung nào được chọn thì trong khung đầu tiên đang thấy. */
const inEditor = (selector: string): HTMLElement | null =>
  visible(`[data-tabset-active] ${selector}`) ?? visible(selector);

export const STOPS: Stop[] = [
  {
    id: 'sidebar',
    title: () => t('Thanh bên'),
    about: () =>
      t('Collection, môi trường và lịch sử nằm ở đây. Thứ bạn lưu là file trong workspace.'),
    prepare: () => {
      showArea('sidebar', 'collections');
      // Cửa sổ hẹp thì khung này nằm đè lên, không cất đi thì nó che đúng những chỗ chỉ tiếp theo.
      return () => useFolding.setState({ peek: null });
    },
    find: () => visible('[data-region="sidebar"] > *'),
    side: 'right',
  },
  {
    id: 'address',
    title: () => t('Địa chỉ và nút Gửi'),
    about: () => t('Gõ URL hoặc dán lệnh cURL rồi gửi. Params, header và body nằm ngay dưới.'),
    find: () => inEditor('[data-address]')?.parentElement ?? null,
    side: 'bottom',
  },
  {
    id: 'environment',
    title: () => t('Môi trường'),
    about: () =>
      t('Đổi giữa dev, staging, production. Biến {{host}} lấy giá trị theo nơi đang chọn.'),
    find: () => visible('[data-tour="environment"]'),
    side: 'bottom',
  },
  {
    id: 'response',
    title: () => t('Response'),
    about: () => t('Trạng thái, thời gian, body và kết quả test hiện ở đây.'),
    prepare: () => {
      showPane('both');
      return undefined;
    },
    find: () => inEditor('[data-half="response"]'),
    side: 'top',
  },
  {
    id: 'palette',
    title: () => t('Bảng lệnh'),
    about: () => t('Chưa biết thứ gì nằm đâu thì tìm request, lệnh và cài đặt ở đây.'),
    find: () => visible('[data-tour="palette"]'),
    side: 'bottom',
  },
];
