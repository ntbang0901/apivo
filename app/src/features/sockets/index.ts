import { Cable, Eraser, HeartPulse, Save } from 'lucide-react';
import { readUrl } from '@/features/parts/url';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { docOf } from '@/state/docs';
import { showSection } from '@/state/sections';
import { activeItem, newDraft } from '@/state/tabs';
import { clearMessages } from '../parts/messages/clear';
import { turnInto } from '../request/otherKinds';
import { parentForNew } from '../request/start';
import { blankSocket, isSocketAddress, socketFrom } from './doc';
import { english } from './english';
import { connectOnce, disconnect, ping, sendComposed } from './live';
import { MessageSection } from './MessageSection';
import { SettingsSection } from './SettingsSection';
import { SocketEditor } from './SocketEditor';
import { saveComposed, useLoadedMessage } from './saved';
import { moved } from './sessions';
import { isBusy, isOpen, liveOf } from './store';
import { TabDot } from './TabDot';

const activeSocket = () => {
  const id = activeItem();
  return id && docOf(id)?.doc.kind === 'websocket' ? id : null;
};

const startSocket = (url = '') => {
  const doc = { ...blankSocket(), ...readUrl(url, blankSocket()) };
  return newDraft(doc, parentForNew(), { blank: !url });
};

const isSocketKind = (kind: string) => kind === 'websocket';

export const sockets: Feature = {
  id: 'sockets',
  english,
  commands: [
    {
      id: 'socket.new',
      title: () => t('Tạo WebSocket'),
      icon: Cable,
      menu: ['file', 102],
      run: () => startSocket(),
    },
    {
      id: 'socket.saveMessage',
      title: () => t('Lưu tin đang soạn'),
      icon: Save,
      enabled: () => activeSocket() !== null,
      run: () => {
        const id = activeSocket();
        if (!id) return;
        // Ô đặt tên nằm ở mục Tin.
        showSection('websocket', id, 'message');
        saveComposed(id);
      },
    },
    {
      id: 'socket.ping',
      title: () => t('Gửi ping'),
      icon: HeartPulse,
      enabled: () => isOpen(liveOf(activeSocket() ?? '')),
      run: () => ping(activeSocket() ?? ''),
    },
    {
      id: 'socket.clear',
      title: () => t('Xóa danh sách tin'),
      icon: Eraser,
      enabled: () => liveOf(activeSocket() ?? '') !== undefined,
      run: () => {
        const live = liveOf(activeSocket() ?? '');
        if (live) return clearMessages(live.session);
      },
    },
  ],
  creators: [
    {
      id: 'websocket',
      title: () => 'WebSocket',
      icon: Cable,
      order: 12,
      requestKind: 'WebSocket',
      keywords: 'ws wss',
      command: 'socket.new',
      run: () => startSocket(),
    },
  ],
  paletteReaders: [
    {
      id: 'websocket',
      order: 5,
      read: (text) => {
        const url = text.trim();
        if (!/^wss?:\/\/\S+$/i.test(url)) return null;
        return {
          title: t('Tạo WebSocket {url}', { url }),
          icon: Cable,
          action: t('Tạo'),
          first: true,
          run: () => startSocket(url),
        };
      },
    },
  ],
  // Request HTTP mang địa chỉ ws:// đã bị từ chối lúc gửi thì đổi ngay được từ chỗ báo lỗi.
  sendFixes: [
    {
      id: 'websocket',
      order: 5,
      steps: (id, { error }) => {
        const doc = docOf(id)?.doc;
        const isOne = doc?.kind === 'request' && isSocketAddress(doc.url);
        if (!isOne || error?.code !== 'ERR_INVALID_PROTOCOL') return [];
        const run = () => turnInto(id, 'websocket');
        return [{ label: t('Đổi thành {name}', { name: 'WebSocket' }), primary: true, run }];
      },
    },
  ],
  itemKinds: [
    {
      kind: 'websocket',
      title: () => 'WebSocket',
      label: 'WS',
      blank: blankSocket,
      from: socketFrom,
      go: {
        title: (id) => (isOpen(liveOf(id)) ? t('Gửi tin') : t('Nối')),
        enabled: () => true,
        run: (id) => (isOpen(liveOf(id)) ? sendComposed(id) : connectOnce(id)),
      },
      stop: { enabled: (id) => isBusy(liveOf(id)), run: (id) => disconnect(id) },
      tabMark: TabDot,
      moved: (from, to) => {
        moved(from, to);
        const loaded = useLoadedMessage.getState()[from];
        if (loaded) useLoadedMessage.setState({ [to]: loaded });
      },
      claims: (url) => (isSocketAddress(url) ? t('Đây là địa chỉ WebSocket') : null),
    },
  ],
  requestSections: [
    {
      id: 'message',
      title: () => t('Tin'),
      order: 5,
      first: true,
      component: MessageSection,
      holds: ['message', 'messages'],
      accepts: isSocketKind,
    },
    {
      id: 'settings',
      title: () => t('Cài đặt'),
      order: 60,
      component: SettingsSection,
      holds: ['settings', 'connection'],
      accepts: isSocketKind,
    },
  ],
  editors: { websocket: SocketEditor },
};
