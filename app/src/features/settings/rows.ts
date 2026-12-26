import { t } from '@/i18n';
import { SETTING_GROUPS } from '../parts/sendSettings';

/** Tên các dòng của từng trang, đúng như chữ hiện trên trang, để bảng lệnh tìm tới được. */
export const ROWS: Record<string, () => string[]> = {
  general: () => [
    t('Nền'),
    t('Ngôn ngữ'),
    t('Cỡ giao diện'),
    t('Chỗ hiện response'),
    t('Bấm một lần chỉ mở tạm'),
    t('Hỏi trước khi đóng tab còn thay đổi chưa lưu'),
    t('Tự lưu'),
  ],
  editor: () => [
    t('Font chữ'),
    t('Cỡ chữ'),
    t('Mỗi cấp thụt vào'),
    t('Thụt dòng bằng ký tự Tab'),
    t('Xuống dòng khi hết chỗ'),
    t('Hiện số dòng'),
    t('Tự đóng ngoặc và nháy'),
    t('Dùng phím của Vim'),
  ],
  send: () => [
    ...SETTING_GROUPS.flatMap(({ rows }) => rows.map(({ title }) => title())),
    'Cache-Control: no-cache',
    t('Mã riêng cho mỗi lần gửi'),
    t('Response lớn nhất'),
    t('Script chạy lâu nhất'),
    t('Cho request gửi file nằm ngoài thư mục workspace'),
  ],
  proxy: () => [t('Đi qua proxy')],
  certificates: () => [t('Chứng chỉ của bạn'), t('CA được tin thêm'), t('Gỡ lỗi TLS')],
  data: () => [
    t('Ghi lại mỗi lần gửi'),
    t('Giữ cả response'),
    t('Số lần gửi được giữ'),
    t('Xóa lịch sử của workspace này'),
    t('Dữ liệu nằm ở đâu'),
  ],
};
