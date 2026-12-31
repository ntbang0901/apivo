import type { Feature } from '@/shell/registry';
import { vietnamese as shellVietnamese } from '@/shell/vietnamese';
import { agent } from './agent';
import { assist } from './assist';
import { changes } from './changes';
import { chat } from './chat';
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
import { server } from './server';
import { settings } from './settings';
import { snippets } from './snippets';
import { sockets } from './sockets';
import { specification } from './specification';
import { sync } from './sync';
import { templates } from './templates';
import { terminal } from './terminal';
import { trash } from './trash';
import { updates } from './updates';
import { variables } from './variables';
import { vault } from './vault';
import { visualizer } from './visualizer';
import { workspaces } from './workspaces';

/** Parts shared by several features. */
const parts: Feature = { id: 'parts', vietnamese: { ...vietnamese, ...shellVietnamese } };

/** Every feature of the app. Adding a feature means adding a line here. */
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
  specification,
  console,
  agent,
  chat,
  assist,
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
  server,
  changes,
  problems,
  files,
  scan,
  intro,
  updates,
];
