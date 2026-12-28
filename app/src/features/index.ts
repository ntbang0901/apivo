import type { Feature } from '@/shell/registry';
import { vietnamese as shellVietnamese } from '@/shell/vietnamese';
import { changes } from './changes';
import { checks } from './checks';
import { collections } from './collections';
import { console } from './console';
import { cookies } from './cookies';
import { datasets } from './datasets';
import { environments } from './environments';
import { examples } from './examples';
import { exporting } from './export';
import { files } from './files';
import { git } from './git';
import { grpc } from './grpc';
import { history } from './history';
import { importing } from './import';
import { info } from './info';
import { intro } from './intro';
import { jump } from './jump';
import { mocks } from './mocks';
import { oauth } from './oauth';
import { vietnamese } from './parts/vietnamese';
import { problems } from './problems';
import { request } from './request';
import { runner } from './runner';
import { scan } from './scan';
import { search } from './search';
import { settings } from './settings';
import { snippets } from './snippets';
import { sockets } from './sockets';
import { sync } from './sync';
import { templates } from './templates';
import { terminal } from './terminal';
import { trash } from './trash';
import { updates } from './updates';
import { variables } from './variables';
import { vault } from './vault';
import { visualizer } from './visualizer';
import { workspaces } from './workspaces';

/** Các thành phần nhiều tính năng dùng chung. */
const parts: Feature = { id: 'parts', vietnamese: { ...vietnamese, ...shellVietnamese } };

/** Mọi tính năng của app. Thêm một tính năng là thêm một dòng ở đây. */
export const FEATURES: Feature[] = [
  parts,
  request,
  sockets,
  grpc,
  collections,
  checks,
  visualizer,
  examples,
  templates,
  environments,
  variables,
  datasets,
  history,
  runner,
  mocks,
  search,
  cookies,
  oauth,
  importing,
  exporting,
  console,
  terminal,
  snippets,
  info,
  jump,
  trash,
  settings,
  workspaces,
  vault,
  git,
  sync,
  changes,
  problems,
  files,
  scan,
  intro,
  updates,
];
