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
    title: () => t('Sidebar'),
    about: () =>
      t(
        'Collections, environments and history live here. What you save is a file in the workspace.',
      ),
    prepare: () => {
      showArea('sidebar', 'collections');
      // Cửa sổ hẹp thì khung này nằm đè lên, không cất đi thì nó che đúng những chỗ chỉ tiếp theo.
      return () => useFolding.setState({ peek: null });
    },
    find: () => visible('[data-tour="sidebar"]'),
    side: 'right',
  },
  {
    id: 'address',
    title: () => t('URL bar and Send'),
    about: () =>
      t('Type a URL or paste a cURL command, then send. Params, headers and body are right below.'),
    find: () => inEditor('[data-address]')?.parentElement ?? null,
    side: 'bottom',
  },
  {
    id: 'environment',
    title: () => t('Environments'),
    about: () =>
      t(
        'Switch between dev, staging and production. {{host}} takes its value from the one you pick.',
      ),
    find: () => visible('[data-tour="environment"]'),
    side: 'bottom',
  },
  {
    id: 'response',
    title: () => t('Response'),
    about: () => t('Status, time, body and test results show up here.'),
    prepare: () => {
      showPane('both');
      return undefined;
    },
    find: () => inEditor('[data-half="response"]'),
    side: 'top',
  },
  {
    id: 'palette',
    title: () => t('Command palette'),
    about: () => t("Can't find something? Search requests, commands and settings here."),
    find: () => visible('[data-tour="palette"]'),
    side: 'bottom',
  },
];
