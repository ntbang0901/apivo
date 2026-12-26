import type { Feature } from '@/shell/registry';
import { collections } from './collections';
import { console } from './console';
import { cookies } from './cookies';
import { environments } from './environments';
import { history } from './history';
import { importing } from './import';
import { english } from './parts/english';
import { request } from './request';
import { settings } from './settings';
import { terminal } from './terminal';
import { workspaces } from './workspaces';

/** Các thành phần nhiều tính năng dùng chung. */
const parts: Feature = { id: 'parts', english };

/** Mọi tính năng của app. Thêm một tính năng là thêm một dòng ở đây. */
export const FEATURES: Feature[] = [
  parts,
  request,
  collections,
  environments,
  history,
  cookies,
  importing,
  console,
  terminal,
  settings,
  workspaces,
];
