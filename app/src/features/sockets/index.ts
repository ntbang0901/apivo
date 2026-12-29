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
import { connectOnce, disconnect, ping, sendComposed } from './live';
import { MessageSection } from './MessageSection';
import { SettingsSection } from './SettingsSection';
import { SocketEditor } from './SocketEditor';
import { saveComposed, useLoadedMessage } from './saved';
import { moved } from './sessions';
import { isBusy, isOpen, liveOf } from './store';
import { TabDot } from './TabDot';
import { vietnamese } from './vietnamese';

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
  vietnamese,
  commands: [
    {
      id: 'socket.new',
      title: () => t('New WebSocket'),
      icon: Cable,
      menu: ['file', 102],
      run: () => startSocket(),
    },
    {
      id: 'socket.saveMessage',
      title: () => t('Save the message being written'),
      icon: Save,
      enabled: () => activeSocket() !== null,
      run: () => {
        const id = activeSocket();
        if (!id) return;
        // The naming field is in the Messages section.
        showSection('websocket', id, 'message');
        saveComposed(id);
      },
    },
    {
      id: 'socket.ping',
      title: () => t('Send ping'),
      icon: HeartPulse,
      enabled: () => isOpen(liveOf(activeSocket() ?? '')),
      run: () => ping(activeSocket() ?? ''),
    },
    {
      id: 'socket.clear',
      title: () => t('Clear the message list'),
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
          title: t('New WebSocket {url}', { url }),
          icon: Cable,
          action: t('Create'),
          first: true,
          run: () => startSocket(url),
        };
      },
    },
  ],
  // An HTTP request with a ws:// address rejected at send can be switched right from the error.
  sendFixes: [
    {
      id: 'websocket',
      order: 5,
      steps: (id, { error }) => {
        const doc = docOf(id)?.doc;
        const isOne = doc?.kind === 'request' && isSocketAddress(doc.url);
        if (!isOne || error?.code !== 'ERR_INVALID_PROTOCOL') return [];
        const run = () => turnInto(id, 'websocket');
        return [{ label: t('Change to {name}', { name: 'WebSocket' }), primary: true, run }];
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
        title: (id) => (isOpen(liveOf(id)) ? t('Send message') : t('Connect')),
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
      claims: (url) => (isSocketAddress(url) ? t('This is a WebSocket URL') : null),
    },
  ],
  requestSections: [
    {
      id: 'message',
      title: () => t('Message'),
      order: 5,
      first: true,
      component: MessageSection,
      holds: ['message', 'messages'],
      accepts: isSocketKind,
    },
    {
      id: 'settings',
      title: () => t('Settings'),
      order: 60,
      component: SettingsSection,
      holds: ['settings', 'connection'],
      accepts: isSocketKind,
    },
  ],
  editors: { websocket: SocketEditor },
};
