import type { Doc } from '@/engine/api';
import { t } from '@/i18n';

type KeysOf<T> = T extends unknown ? keyof T : never;

/** Mọi khóa ngoài cùng trong file của các loại phần tử, và thứ tự của nó trong danh sách. */
type Part = KeysOf<Doc> | 'order';

/** Kiểu `Record` ở đây để phần tử có thêm khóa mà quên đặt tên thì không qua được bước kiểm kiểu. */
const PARTS: Record<Part, () => string> = {
  kind: () => t('Type'),
  name: () => t('Name'),
  description: () => t('Docs'),
  tags: () => t('Tags'),
  method: () => 'Method',
  url: () => 'URL',
  params: () => 'Params',
  pathParams: () => t('Path variables'),
  headers: () => 'Headers',
  auth: () => t('Authorization'),
  body: () => 'Body',
  savedBodies: () => t('Saved bodies'),
  scripts: () => 'Scripts',
  checks: () => t('Checks'),
  settings: () => t('Settings'),
  examples: () => t('Examples'),
  link: () => t('Linked request'),
  message: () => t('Current message'),
  messages: () => t('Saved messages'),
  connection: () => t('Connection'),
  definition: () => t('gRPC definition'),
  metadata: () => 'Metadata',
  options: () => t('Call settings'),
  grpc: () => t('gRPC definition'),
  variables: () => t('Variables'),
  environments: () => t('Environments'),
  runs: () => t('Saved runs'),
  status: () => t('Status'),
  color: () => t('Color'),
  careful: () => t('Production environment mark'),
  confirmChanges: () => t('Ask before sending'),
  extends: () => t('Extends'),
  collection: () => t('Answer with examples from'),
  environment: () => t('Take variable values from environment'),
  port: () => t('Port'),
  cors: () => t('Allow web pages to call (CORS)'),
  match: () => t('Choose an example'),
  address: () => t('Environment pointing at the mock'),
  scenarios: () => t('Scenarios'),
  answers: () => t('Answers with'),
  maxBody: () => t('Largest body'),
  sessions: () => t('Separate state per session'),
  from: () => t('Code source'),
  helpers: () => t('Shared files'),
  sources: () => t('Sources'),
  views: () => 'View',
  order: () => t('Order'),
};

/** Tên của một phần như người dùng thấy ở khung soạn. Khóa app không biết thì giữ nguyên. */
export const partName = (key: string): string =>
  (PARTS as Partial<Record<string, () => string>>)[key]?.() ?? key;
