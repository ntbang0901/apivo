import { t } from '@/i18n';
import type { OptionTexts } from '../parts/OptionFields';

export const OPTION_TEXTS: OptionTexts = {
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
    title: () => t('Giới hạn thời gian, tính bằng ms'),
    hint: () => t('0 là theo cài đặt của request'),
  },
  trimBody: { title: () => t('Bỏ khoảng trắng ở hai đầu body') },
};
