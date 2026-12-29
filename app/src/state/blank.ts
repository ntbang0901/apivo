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
import { isSaying, t } from '@/i18n';

const scripts = (): Scripts => ({ beforeRequest: '', afterResponse: '' });

export const blankSettings = (): SendSettings => ({
  httpVersion: null,
  verifyTls: null,
  followRedirects: null,
  maxRedirects: null,
  keepMethod: null,
  keepAuthorization: null,
  sendReferer: null,
  urlRules: null,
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

/** The default name of each new item kind, in the current language. */
const NEW_NAMES = [() => t('New request'), () => t('New WebSocket§name')];

/** The default name `name` carries, `undefined` once the user named it. */
export const newNameOf = (name: string): (() => string) | undefined =>
  NEW_NAMES.find((said) => isSaying(name, said));

/** The user has not named it. */
export const isUnnamed = (name: string): boolean => newNameOf(name) !== undefined;

export const blankRequest = (request: Partial<RequestDoc> = {}): RequestDoc => ({
  name: t('New request'),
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
  checks: [],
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
  checks: [],
  settings: blankSettings(),
  grpc: { definition: null },
});

export const blankCollection = (name: string): CollectionDoc => ({
  ...blankFolder(name),
  status: '',
  variables: [],
  environments: [],
  runs: [],
});

export const blankEnvironment = (name: string): EnvironmentDoc => ({
  name,
  description: '',
  color: '',
  careful: false,
  confirmChanges: false,
  extends: null,
  variables: [],
});

export type DocOf<K extends Doc['kind']> = Extract<Doc, { kind: K }>;
