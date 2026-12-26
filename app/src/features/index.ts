import { english as shellEnglish } from '@/shell/english';
import type { Feature } from '@/shell/registry';
import { collections } from './collections';
import { console } from './console';
import { environments } from './environments';
import { info } from './info';
import { jump } from './jump';
import { english } from './parts/english';
import { request } from './request';
import { settings } from './settings';

/** Các thành phần nhiều tính năng dùng chung. */
const parts: Feature = { id: 'parts', english: { ...english, ...shellEnglish } };

/** Mọi tính năng của app. Thêm một tính năng là thêm một dòng ở đây. */
export const FEATURES: Feature[] = [
  parts,
  request,
  collections,
  environments,
  console,
  info,
  jump,
  settings,
];
