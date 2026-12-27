import type { SendReport } from '@/engine/api';
import { openProxy } from '@/features/parts/openProxy';
import { formatDate, formatNumber, t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { showSection } from '@/state/sections';
import { undoable } from '../parts/undo';
import { send } from '../request/UrlBar';
import { jsonBodyOf } from './asJson';

export interface Step {
  label: string;
  run: () => void;
}

export interface Advice {
  text: string;
  steps: Step[];
}

/** Nên xem gì tiếp với mã trạng thái này. `null` khi không có gì phải làm. */
export function adviceFor(id: string, { response }: SendReport): Advice | null {
  if (!response) return null;
  const { status, headers } = response;
  const header = (wanted: string) =>
    headers.find(({ name }) => name.toLowerCase() === wanted)?.value.trim() ?? '';
  const inRequest = (section: string, label: string): Step => ({
    label,
    run: () => showSection('request', id, section),
  });
  const inResponse = (section: string, label: string): Step => ({
    label,
    run: () => showSection('response', id, section),
  });
  const readBody = inResponse('body', t('Xem body'));
  const openAuth = inRequest('auth', t('Mở Xác thực'));
  const again: Step = { label: t('Gửi lại'), run: () => void send(id) };

  switch (status) {
    case 301:
    case 302:
    case 303:
    case 307:
    case 308:
      return {
        text: t(
          'Địa chỉ mới nằm ở header Location. App chỉ tự đi theo khi được bật trong Cài đặt.',
        ),
        steps: [
          inResponse('headers', t('Xem Headers')),
          inRequest('settings', t('Mở cài đặt của request')),
        ],
      };
    case 400:
    case 422:
      return {
        text: t('Body của response thường nói rõ chỗ nào sai.'),
        steps: [readBody, inRequest('body', t('Sửa body đang gửi'))],
      };
    case 401: {
      const [scheme] = header('www-authenticate').split(/[\s,]/);
      return {
        text: scheme
          ? t('Server đòi đăng nhập bằng {scheme}.', { scheme })
          : t('Kiểm tra kiểu xác thực và token đang dùng còn hạn không.'),
        steps: [openAuth],
      };
    }
    case 403:
      return {
        text: t('Kiểm tra tài khoản hoặc token đang dùng có quyền này không.'),
        steps: [openAuth, readBody],
      };
    case 404:
      return {
        text: t('Kiểm tra đường dẫn và giá trị của các biến nằm trong đó.'),
        steps: [inRequest('params', t('Mở Params')), readBody],
      };
    case 405: {
      const methods = header('allow')
        .split(',')
        .flatMap((one) => one.trim().toUpperCase() || []);
      return {
        text: methods.length
          ? t('Server nhận: {methods}.', { methods: methods.join(', ') })
          : t('Chọn method khác ở đầu thanh địa chỉ.'),
        steps: methods.slice(0, MOST_METHODS).map((method) => ({
          label: t('Đổi sang {method}', { method }),
          run: () => editDoc<'request'>(id, { method }),
        })),
      };
    }
    case 406:
      return {
        text: t('Sửa hoặc bỏ header Accept.'),
        steps: [inRequest('headers', t('Mở Headers'))],
      };
    case 407:
      return {
        text: t('Điền tên đăng nhập và mật khẩu của proxy.'),
        steps: [{ label: t('Mở cài đặt proxy'), run: () => void openProxy(id) }],
      };
    case 409:
      return {
        text: t('Lấy lại bản mới nhất rồi thử lại. Body thường nói rõ đụng ở đâu.'),
        steps: [readBody],
      };
    case 415:
      return {
        text: t('Chọn đúng kiểu body, hoặc sửa header Content-Type.'),
        steps: [
          ...switchToJson(id),
          inRequest('body', t('Mở Body')),
          inRequest('headers', t('Mở Headers')),
        ],
      };
    case 429:
    case 503: {
      const wait = waitFrom(header('retry-after'));
      return { text: wait ?? t('Chờ một lúc rồi gửi lại.'), steps: [again] };
    }
  }
  if (status < 500 || status > 599) return null;
  return {
    text: t('Body của response và log của server thường nói rõ lý do.'),
    steps: [readBody, again],
  };
}

const MOST_METHODS = 4;

/** Server đòi JSON mà body đang là form hay chữ thì đổi được ngay. */
function switchToJson(id: string): Step[] {
  const doc = docOf(id)?.doc;
  const text = doc?.kind === 'request' ? jsonBodyOf(doc.body) : null;
  if (doc?.kind !== 'request' || text === null) return [];
  const run = () => {
    const { body, headers } = doc;
    // Header gõ tay thắng kiểu mà app tự đặt theo body, nên phải tắt cái đang ép kiểu khác.
    const freed = headers.map((header) =>
      /^content-type$/i.test(header.name) && !/json/i.test(header.value ?? '')
        ? { ...header, enabled: false }
        : header,
    );
    editDoc<'request'>(id, { body: { ...body, type: 'json', text }, headers: freed });
    undoable(t('Đã chuyển body sang JSON'), () => editDoc<'request'>(id, { body, headers }));
  };
  return [{ label: t('Chuyển body sang JSON'), run }];
}

/** `Retry-After` là số giây, hoặc một thời điểm. */
function waitFrom(value: string): string | null {
  if (/^\d+$/.test(value)) {
    return t('Server muốn chờ {count} giây rồi mới gửi lại.', {
      count: formatNumber(Number(value)),
    });
  }
  const at = Date.parse(value);
  if (Number.isNaN(at)) return null;
  const time = formatDate(at, { dateStyle: 'medium', timeStyle: 'medium' });
  return t('Server muốn chờ tới {time} rồi mới gửi lại.', { time });
}
