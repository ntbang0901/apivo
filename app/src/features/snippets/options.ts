import { t } from '@/i18n';
import type { OptionTexts } from '../parts/OptionFields';

export const OPTION_TEXTS: OptionTexts = {
  shell: {
    title: () => t('Chạy ở'),
    hint: () => t('Đổi dấu nháy và dấu nối dòng cho đúng cửa sổ lệnh'),
    values: {
      sh: () => 'macOS, Linux',
      cmd: () => 'Windows cmd',
      powershell: () => 'PowerShell 7',
    },
  },
  keepMethod: {
    title: () => t('Giữ method khi chuyển hướng'),
    hint: () => t('Không thì POST có thể thành GET ở địa chỉ mới'),
  },
  silent: {
    title: () => t('Ẩn thanh tiến độ'),
    hint: () => t('Chỉ in nội dung trả về, không in tiến độ hay lỗi'),
  },
  multiLine: { title: () => t('Viết trên nhiều dòng') },
  longFlags: {
    title: () => t('Dùng tên cờ dài'),
    hint: () => t('Ví dụ {long} thay cho {short}', { long: '--header', short: '-H' }),
  },
  quotes: {
    title: () => t('Kiểu dấu nháy'),
    values: { single: () => t('Nháy đơn'), double: () => t('Nháy kép') },
  },
  async: {
    title: () => t('Viết bằng async/await'),
    hint: () => t('Tắt thì viết bằng {way}', { way: '.then()' }),
  },
  frame: {
    title: () => t('Kèm khung chương trình'),
    hint: () => t('Có đủ import và hàm chính để chạy được ngay'),
  },
  indentType: {
    title: () => t('Thụt lề bằng'),
    values: { space: () => t('Dấu cách'), tab: () => 'Tab' },
  },
  indentCount: { title: () => t('Số ký tự cho mỗi cấp thụt lề') },
  followRedirects: {
    title: () => t('Đi theo chuyển hướng'),
    values: {
      request: () => t('Theo cài đặt của request'),
      on: () => t('Có'),
      off: () => t('Không'),
    },
  },
  timeout: {
    title: () => t('Giới hạn thời gian, tính bằng giây'),
    hint: () => t('0 là theo cài đặt của request'),
  },
  trimBody: { title: () => t('Bỏ khoảng trắng ở hai đầu body') },
};
