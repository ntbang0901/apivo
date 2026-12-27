import type { Doc } from '@/engine/api';
import { t } from '@/i18n';

type KeysOf<T> = T extends unknown ? keyof T : never;

/** Mọi khóa ngoài cùng trong file của các loại phần tử, và thứ tự của nó trong danh sách. */
type Part = KeysOf<Doc> | 'order';

/** Kiểu `Record` ở đây để phần tử có thêm khóa mà quên đặt tên thì không qua được bước kiểm kiểu. */
const PARTS: Record<Part, () => string> = {
  kind: () => t('Loại'),
  name: () => t('Tên'),
  description: () => t('Tài liệu'),
  tags: () => t('Nhãn'),
  method: () => 'Method',
  url: () => 'URL',
  params: () => 'Params',
  pathParams: () => t('Biến trong đường dẫn'),
  headers: () => 'Headers',
  auth: () => t('Xác thực'),
  body: () => 'Body',
  savedBodies: () => t('Các body đã đặt tên'),
  scripts: () => 'Scripts',
  checks: () => t('Kiểm tra§bảng'),
  settings: () => t('Cài đặt'),
  examples: () => t('Ví dụ'),
  link: () => t('Request gốc'),
  message: () => t('Tin đang soạn'),
  messages: () => t('Tin đã lưu'),
  connection: () => t('Kết nối'),
  definition: () => t('Định nghĩa gRPC'),
  metadata: () => 'Metadata',
  options: () => t('Cài đặt lời gọi'),
  grpc: () => t('Định nghĩa gRPC'),
  variables: () => t('Biến'),
  environments: () => t('Môi trường đi kèm'),
  runs: () => t('Cách chạy§đã lưu'),
  status: () => t('Trạng thái'),
  color: () => t('Màu'),
  careful: () => t('Đánh dấu môi trường thật'),
  confirmChanges: () => t('Hỏi lại trước khi gửi'),
  extends: () => t('Kế thừa§phần'),
  collection: () => t('Trả lời bằng ví dụ của'),
  environment: () => t('Lấy giá trị biến từ môi trường'),
  port: () => t('Cổng'),
  cors: () => t('Cho trang web gọi (CORS)'),
  match: () => t('Chọn ví dụ'),
  address: () => t('Môi trường trỏ vào mock'),
  scenarios: () => t('Kịch bản§nhiều'),
  answers: () => t('Trả lời bằng'),
  maxBody: () => t('Cỡ body lớn nhất'),
  sessions: () => t('State riêng theo phiên'),
  from: () => t('Nguồn sinh code'),
  helpers: () => t('File dùng chung'),
  sources: () => t('Các nguồn'),
  views: () => 'View',
  order: () => t('Thứ tự§phần'),
};

/** Tên của một phần như người dùng thấy ở khung soạn. Khóa app không biết thì giữ nguyên. */
export const partName = (key: string): string =>
  (PARTS as Partial<Record<string, () => string>>)[key]?.() ?? key;
