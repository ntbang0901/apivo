import type { Doc } from '@/engine/api';
import { t } from '@/i18n';

type KeysOf<T> = T extends unknown ? keyof T : never;

/** Every top-level file key of the item kinds, and its order in the list. */
type Part = KeysOf<Doc> | 'order';

/** The `Record` type makes adding a key without naming it fail type checking. */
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
  runs: () => t('Run configurations'),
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
  views: () => t('Views'),
  order: () => t('Order'),
};

/** The name of a part as users see it in the editor. Keys the app does not know are kept. */
export const partName = (key: string): string =>
  (PARTS as Partial<Record<string, () => string>>)[key]?.() ?? key;
