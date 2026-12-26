import type {
  BodyDoc,
  CollectionDoc,
  Doc,
  EnvironmentDoc,
  Field,
  FolderDoc,
  PartDoc,
  RequestDoc,
  Scripts,
  SendSettings,
} from '@/engine/api';
import { englishOf, t } from '@/i18n';

const scripts = (): Scripts => ({ beforeRequest: '', afterResponse: '' });

export const blankSettings = (): SendSettings => ({
  httpVersion: null,
  verifyTls: null,
  followRedirects: null,
  maxRedirects: null,
  keepMethod: null,
  keepAuthorization: null,
  sendReferer: null,
  encodeUrl: null,
  useCookies: null,
  alwaysSendBody: null,
  lenientParsing: null,
  serverCipherOrder: null,
  timeoutMs: null,
  disabledTls: [],
  ciphers: [],
  hiddenHeaders: [],
});

export const blankBody = (): BodyDoc => ({
  type: 'none',
  text: '',
  form: [],
  parts: [],
  file: '',
  query: '',
  variables: '',
  operationName: '',
});

export const blankField = (field: Partial<Field> = {}): Field => ({
  name: '',
  value: '',
  description: '',
  enabled: true,
  ...field,
});

export const blankPart = (part: Partial<PartDoc> = {}): PartDoc => ({
  name: '',
  type: 'text',
  value: '',
  files: [],
  content: '',
  contentType: '',
  fileName: '',
  description: '',
  enabled: true,
  ...part,
});

const UNNAMED = 'New request';

/** Người dùng chưa đặt tên. Tên mặc định theo ngôn ngữ lúc tạo, và ngôn ngữ có thể đã đổi từ đó. */
export const isUnnamed = (name: string): boolean => name === UNNAMED || englishOf(name) === UNNAMED;

export const blankRequest = (request: Partial<RequestDoc> = {}): RequestDoc => ({
  name: t('Request mới'),
  description: '',
  tags: [],
  method: 'GET',
  url: '',
  params: [],
  pathParams: [],
  headers: [],
  auth: null,
  body: blankBody(),
  savedBodies: [],
  scripts: scripts(),
  settings: blankSettings(),
  examples: [],
  ...request,
});

export const blankFolder = (name: string): FolderDoc => ({
  name,
  description: '',
  tags: [],
  headers: [],
  auth: null,
  scripts: scripts(),
  settings: blankSettings(),
});

export const blankCollection = (name: string): CollectionDoc => ({
  ...blankFolder(name),
  status: '',
  variables: [],
  environments: [],
});

export const blankEnvironment = (name: string): EnvironmentDoc => ({
  name,
  description: '',
  color: '',
  extends: null,
  variables: [],
});

export type DocOf<K extends Doc['kind']> = Extract<Doc, { kind: K }>;
