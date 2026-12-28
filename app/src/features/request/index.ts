import {
  ArrowUpFromLine,
  Download,
  Eraser,
  Link,
  Plus,
  RotateCcw,
  Square,
  TextAlignStart,
  WandSparkles,
} from 'lucide-react';
import type { Kind } from '@/engine/api';
import { splitQuery } from '@/features/parts/url';
import { t } from '@/i18n';
import { type Feature, itemKindOf } from '@/shell/registry';
import { blankRequest, blankSettings } from '@/state/blank';
import { docOf, useDoc } from '@/state/docs';
import { equal } from '@/state/equal';
import { onAnswer, useSends } from '@/state/send';
import { activeItem } from '@/state/tabs';
import { isItem } from '@/state/tree';
import { NO_AUTH } from '../parts/authKinds';
import { hasBody } from '../parts/body/kinds';
import { useCommon } from '../parts/common';
import { canFormat, format } from '../parts/formatting';
import { BodySection as ResponseBody } from '../response/body/BodySection';
import { bodyCommands } from '../response/body/commands';
import { readBodyAhead } from '../response/body/reading';
import { clearResponse } from '../response/clear';
import { english as responseEnglish } from '../response/english';
import { canRetest, retest } from '../response/retest';
import { CookiesSection, useCookieCount } from '../response/sections/CookiesSection';
import { HeadersSection as ResponseHeaders } from '../response/sections/HeadersSection';
import { NetworkSection } from '../response/sections/NetworkSection';
import { TestsSection, useTestFailing, useTestMark } from '../response/sections/TestsSection';
import { BodySection } from './body/BodySection';
import { english } from './english';
import { QuickTry } from './QuickTry';
import { RequestEditor } from './RequestEditor';
import { HeadersSection, useHeaderCount } from './sections/HeadersSection';
import {
  AuthSection,
  DocsSection,
  ParamsSection,
  ScriptsSection,
  SettingsSection,
} from './sections/simple';
import { startRequest } from './start';
import { paletteReaders } from './typed';
import { cancel, focusAddress, send, sendAndSave } from './UrlBar';

onAnswer(readBodyAhead);

const activeRequest = () => {
  const id = activeItem();
  return id && docOf(id)?.doc.kind === 'request' ? id : null;
};

/** Mục đang mở cùng loại của nó, khi đã có tính năng soạn được loại đó. */
const activeKind = () => {
  const id = activeItem();
  const kind = id ? itemKindOf(docOf(id)?.doc.kind) : undefined;
  return id && kind ? { id, kind } : null;
};

/** gRPC không có params, còn header của nó là metadata, sửa ở mục riêng. */
const hasHeaders = (kind: Kind) => isItem(kind) && kind !== 'grpc';

const useRequest = (id: string) => useDoc<'request'>(id);
const enabled = (rows: { enabled: boolean }[] = []) => rows.filter((row) => row.enabled).length;

export const request: Feature = {
  id: 'request',
  english: { ...english, ...responseEnglish },
  welcome: [{ id: 'quick-try', order: 10, component: QuickTry }],
  commands: [
    {
      id: 'request.new',
      title: () => t('Request mới'),
      shortcut: 'Mod+T',
      icon: Plus,
      menu: ['file', 100],
      run: () => startRequest(),
    },
    {
      id: 'request.send',
      title: () => t('Gửi hoặc nối'),
      shortcut: 'Mod+Enter',
      icon: ArrowUpFromLine,
      enabled: () => {
        const open = activeKind();
        return open?.kind.go.enabled(open.id) ?? false;
      },
      menu: ['request', 100],
      run: () => {
        const open = activeKind();
        return open?.kind.go.run(open.id);
      },
    },
    {
      id: 'request.sendAndSave',
      title: () => t('Gửi rồi lưu response thành file…'),
      shortcut: 'Mod+Shift+Enter',
      icon: Download,
      enabled: () => activeRequest() !== null,
      menu: ['request', 105],
      run: () => {
        const id = activeRequest();
        if (id) void sendAndSave(id);
      },
    },
    {
      id: 'request.address',
      title: () => t('Tới ô địa chỉ'),
      shortcut: 'Mod+L',
      icon: Link,
      enabled: () => activeKind() !== null,
      menu: ['request', 120],
      run: focusAddress,
    },
    {
      id: 'request.format',
      title: () => t('Làm đẹp phần đang soạn'),
      shortcut: 'Mod+B',
      icon: WandSparkles,
      enabled: canFormat,
      menu: ['request', 200],
      run: () => format(),
    },
    {
      id: 'request.cancel',
      title: () => t('Hủy hoặc ngắt'),
      shortcut: 'Mod+.',
      icon: Square,
      enabled: () => {
        const open = activeKind();
        return open?.kind.stop.enabled(open.id) ?? false;
      },
      menu: ['request', 110],
      run: () => {
        const open = activeKind();
        return open?.kind.stop.run(open.id);
      },
    },
    {
      id: 'request.retest',
      title: () => t('Chạy lại test với response đang hiện'),
      icon: RotateCcw,
      enabled: () => canRetest(activeRequest() ?? ''),
      menu: ['request', 130],
      run: () => {
        const id = activeRequest();
        if (id) return retest(id);
      },
    },
    ...bodyCommands,
  ],
  creators: [
    {
      id: 'request',
      title: () => 'Request',
      icon: ArrowUpFromLine,
      order: 10,
      requestKind: 'HTTP',
      keywords: 'http rest api',
      command: 'request.new',
      run: () => startRequest(),
    },
  ],
  paletteReaders,
  itemKinds: [
    {
      kind: 'request',
      title: () => 'Request',
      label: 'HTTP',
      blank: () => ({ kind: 'request', ...blankRequest() }),
      go: { title: () => t('Gửi'), enabled: () => true, run: send },
      stop: { enabled: (id) => id in useSends.getState().sending, run: cancel },
    },
  ],
  editors: { request: RequestEditor },
  requestSections: [
    {
      id: 'params',
      title: () => t('Params'),
      order: 10,
      first: true,
      component: ParamsSection,
      holds: ['params', 'pathParams'],
      accepts: hasHeaders,
      useMark: (id) => {
        const doc = useCommon(id);
        return enabled(doc && splitQuery(doc).params) + (doc?.pathParams.length ?? 0);
      },
    },
    {
      id: 'auth',
      title: () => t('Xác thực'),
      order: 20,
      component: AuthSection,
      holds: ['auth'],
      accepts: isItem,
      useMark: (id) => {
        const auth = useCommon(id)?.auth;
        return Boolean(auth && auth.type !== NO_AUTH);
      },
    },
    {
      id: 'headers',
      title: () => t('Headers'),
      order: 30,
      component: HeadersSection,
      holds: ['headers'],
      accepts: hasHeaders,
      useMark: useHeaderCount,
    },
    {
      id: 'body',
      title: () => t('Body'),
      order: 40,
      component: BodySection,
      holds: ['body'],
      useMark: (id) => {
        const doc = useRequest(id);
        return doc ? hasBody(doc.body) : false;
      },
    },
    {
      id: 'scripts',
      title: () => t('Scripts'),
      order: 50,
      component: ScriptsSection,
      holds: ['scripts'],
      useMark: (id) => {
        const scripts = useRequest(id)?.scripts;
        return Boolean(scripts?.beforeRequest.trim() || scripts?.afterResponse.trim());
      },
    },
    {
      id: 'settings',
      title: () => t('Cài đặt'),
      order: 60,
      component: SettingsSection,
      useMark: (id) => !equal(useRequest(id)?.settings ?? blankSettings(), blankSettings()),
    },
    {
      id: 'docs',
      title: () => t('Tài liệu'),
      order: 5,
      icon: TextAlignStart,
      component: DocsSection,
      holds: ['description', 'tags'],
      accepts: isItem,
      useMark: (id) => Boolean(useCommon(id)?.description),
    },
  ],
  responseMenus: [
    {
      id: 'clear',
      order: 95,
      entries: (id, report) => [
        '-',
        { label: t('Xóa response này'), icon: Eraser, onSelect: () => clearResponse(id, report) },
      ],
    },
  ],
  responseSections: [
    { id: 'body', title: () => t('Body'), order: 10, component: ResponseBody },
    {
      id: 'headers',
      title: () => t('Headers'),
      order: 30,
      component: ResponseHeaders,
      useMark: (id) => useSends((state) => state.reports[id]?.response?.headers.length ?? 0),
    },
    {
      id: 'cookies',
      title: () => t('Cookies'),
      order: 20,
      component: CookiesSection,
      useMark: useCookieCount,
    },
    {
      id: 'tests',
      title: () => t('Kết quả test'),
      order: 40,
      component: TestsSection,
      useMark: useTestMark,
      useFailing: useTestFailing,
      brief: () => 'Test',
    },
    { id: 'network', title: () => t('Mạng'), order: 50, component: NetworkSection },
  ],
};
