import type { ScanFinding } from '@/engine/api';
import { t } from '@/i18n';
import { partName } from '@/shell/partNames';

/** Loại bí mật, nói bằng chữ người dùng hiểu. */
export function kindOfSecret({ rule, label }: Pick<ScanFinding, 'rule' | 'label'>): string {
  switch (rule) {
    case 'field':
      return t('một giá trị viết thẳng');
    case 'known':
      return t('giá trị đang cất trong biến bí mật hoặc két');
    case 'random':
      return t('một chuỗi trông như khóa');
    case 'private-key':
      return t('khóa riêng');
    case 'jwt':
      return t('một JWT');
    case 'connection':
      return t('mật khẩu trong chuỗi kết nối');
    case 'url-password':
      return t('mật khẩu trong địa chỉ');
    case 'custom':
      return t('giá trị khớp mẫu “{name}”', { name: label });
    default:
      return label;
  }
}

/** Code của mock không đọc được biến bí mật hay két, nên app không cất hộ được giá trị trong đó. */
export const isMockCode = ({ pointer }: Pick<ScanFinding, 'pointer'>): boolean =>
  /^\/(scenarios|helpers)\/\d+\/code$/.test(pointer);

/** Ô nào của phần tử, ví dụ `Header Authorization`. */
export function placeOfSecret({ pointer, field }: Pick<ScanFinding, 'pointer' | 'field'>): string {
  const [, part = '', , inner] = pointer.split('/');
  const name = field;
  if (isMockCode({ pointer })) return t('Code');
  switch (part) {
    case 'headers':
      return name ? t('Header {name}', { name }) : t('Header');
    case 'params':
    case 'pathParams':
      return name ? t('Tham số {name}', { name }) : t('Tham số');
    case 'auth':
      return name ? t('Ô xác thực {name}', { name }) : t('Ô xác thực');
    case 'variables':
      return name ? t('Biến {name}', { name }) : t('Biến');
    case 'url':
      return t('Địa chỉ');
    case 'savedBodies':
      return t('Body đã lưu§một cái');
    case 'body':
      return name ? t('Ô {name} trong body', { name }) : t('Body');
    case 'scripts':
      return t('Script');
    case 'checks':
      return t('Bảng kiểm tra');
    case 'examples':
      return t('Ví dụ đã lưu');
    case 'message':
    case 'messages':
      return t('Tin nhắn§một cái');
    case 'views':
      return inner === 'query' ? t('Câu SQL') : partName(part);
    case 'sources':
    case 'scenarios':
    case 'match':
    case 'address':
    case 'connection':
    case 'from':
      return partName(part);
    case 'settings':
      return pointer.startsWith('/settings/proxy/') ? t('Proxy riêng') : t('Một ô');
    case 'description':
      return t('Tài liệu');
    case 'name':
      return t('Tên');
    default:
      return t('Một ô');
  }
}
