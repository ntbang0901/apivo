import { t } from '@/i18n';

/** Nghĩa của một mã đóng theo RFC 6455. */
export function meaningOf(code: number): string | null {
  if (code >= 4000 && code <= 4999) return t('Mã riêng của server, xem tài liệu của nó');
  if (code >= 3000 && code <= 3999) return t('Mã của thư viện hay framework mà server dùng');
  const known: Record<number, () => string> = {
    1000: () => t('Đóng bình thường'),
    1001: () => t('Một bên đang rời đi, ví dụ server tắt'),
    1002: () => t('Một bên nhận khung sai giao thức'),
    1003: () => t('Nhận loại dữ liệu không xử lý được'),
    1005: () => t('Bên đóng không nói mã'),
    1006: () => t('Kết nối đứt mà không có lời chào'),
    1007: () => t('Nội dung tin không đúng kiểu, ví dụ chữ không phải UTF-8'),
    1008: () => t('Tin vi phạm quy định của server'),
    1009: () => t('Tin lớn quá mức bên nhận chịu'),
    1010: () => t('Client đòi một phần mở rộng mà server không có'),
    1011: () => t('Server gặp lỗi bên trong'),
    1012: () => t('Server đang khởi động lại'),
    1013: () => t('Server đang quá tải, thử lại sau'),
    1014: () => t('Proxy nhận câu trả lời sai từ server phía sau'),
    1015: () => t('Bắt tay TLS thất bại'),
  };
  return known[code]?.() ?? null;
}
