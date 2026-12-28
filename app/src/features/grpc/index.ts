import { CheckCheck, Network, RotateCw, SendHorizontal } from 'lucide-react';
import { t } from '@/i18n';
import type { Feature } from '@/shell/registry';
import { docOf, useDoc } from '@/state/docs';
import { activeItem, newDraft } from '@/state/tabs';
import { parentForNew } from '../request/start';
import { NetworkSection } from '../response/sections/NetworkSection';
import { GrpcBody } from './answer/BodySection';
import { MetadataSection as ReceivedMetadata, TrailersSection } from './answer/MetadataSections';
import { StreamSection } from './answer/StreamSection';
import { useAnswered, useStreamShown } from './answer/shown';
import { blankGrpc, grpcFromRequest } from './blank';
import { cancelCall, startCall, useCalls } from './calls';
import { DefinitionSection } from './definition/DefinitionSection';
import { GroupSection } from './definition/GroupSection';
import { readDefinition, useDefinitions } from './definitions';
import { GrpcEditor } from './GrpcEditor';
import { MessageSection } from './message/MessageSection';
import { MetadataSection } from './sections/MetadataSection';
import { SettingsSection } from './sections/SettingsSection';
import { composedMessages, finishSending, say, sayChosen } from './sending';
import { vietnamese } from './vietnamese';

const isGrpc = (kind: string) => kind === 'grpc';

const activeGrpc = () => {
  const id = activeItem();
  return id && docOf(id)?.doc.kind === 'grpc' ? id : null;
};

const running = (id: string | null) => (id ? useCalls.getState().running[id] : undefined);

export const startGrpc = (): string => newDraft(blankGrpc(), parentForNew(), { blank: true });

export const grpc: Feature = {
  id: 'grpc',
  vietnamese,
  commands: [
    {
      id: 'grpc.new',
      title: () => t('New gRPC request'),
      icon: Network,
      menu: ['file', 101],
      run: () => startGrpc(),
    },
    {
      id: 'grpc.finish',
      title: () => t('Finish sending'),
      icon: CheckCheck,
      enabled: () => running(activeGrpc())?.canSend ?? false,
      menu: ['request', 111],
      run: () => finishSending(activeGrpc() ?? ''),
    },
    {
      id: 'grpc.sendAll',
      title: () => t('Send all messages'),
      icon: SendHorizontal,
      enabled: () => running(activeGrpc())?.canSend ?? false,
      menu: ['request', 112],
      run: () => {
        const id = activeGrpc();
        if (id) return say(id, composedMessages(id));
      },
    },
    {
      id: 'grpc.reload',
      title: () => t('Reload definition'),
      icon: RotateCw,
      enabled: () => activeGrpc() !== null,
      menu: ['request', 210],
      run: () => readDefinition(activeGrpc() ?? '', { ask: true, refresh: true }),
    },
  ],
  creators: [
    {
      id: 'grpc',
      title: () => t('gRPC request'),
      icon: Network,
      order: 11,
      requestKind: 'gRPC',
      command: 'grpc.new',
      run: () => startGrpc(),
    },
  ],
  itemKinds: [
    {
      kind: 'grpc',
      title: () => t('gRPC request'),
      label: 'gRPC',
      blank: () => blankGrpc(),
      from: grpcFromRequest,
      go: {
        title: (id) => (running(id)?.canSend ? t('Send message') : t('Invoke')),
        enabled: (id) => !running(id) || Boolean(running(id)?.canSend),
        run: (id) => (running(id)?.canSend ? sayChosen(id) : startCall(id)),
      },
      stop: { enabled: (id) => id in useCalls.getState().running, run: cancelCall },
    },
  ],
  editors: { grpc: GrpcEditor },
  requestSections: [
    {
      id: 'message',
      title: () => t('Message'),
      order: 10,
      first: true,
      component: MessageSection,
      holds: ['messages'],
      accepts: isGrpc,
      useMark: (id) => {
        const count = useDoc<'grpc'>(id)?.messages.length ?? 0;
        return count > 1 ? count : 0;
      },
    },
    {
      id: 'metadata',
      title: () => t('Metadata'),
      order: 30,
      component: MetadataSection,
      holds: ['metadata'],
      accepts: isGrpc,
    },
    {
      id: 'definition',
      title: () => t('Definition'),
      order: 45,
      component: DefinitionSection,
      holds: ['definition'],
      accepts: isGrpc,
      useMark: (id) => useDefinitions((all) => Boolean(all[id]?.view?.problems.length)),
    },
    {
      id: 'settings',
      title: () => t('Settings'),
      order: 60,
      component: SettingsSection,
      holds: ['options', 'settings'],
      accepts: isGrpc,
    },
  ],
  groupSections: [{ id: 'grpc', title: () => 'gRPC', order: 65, component: GroupSection }],
  responseSections: [
    {
      id: 'grpc-stream',
      title: () => t('Messages'),
      order: 5,
      component: StreamSection,
      accepts: isGrpc,
      useShown: useStreamShown,
    },
    {
      id: 'grpc-body',
      title: () => t('Response'),
      order: 10,
      component: GrpcBody,
      accepts: isGrpc,
      useShown: useAnswered,
    },
    {
      id: 'grpc-metadata',
      title: () => t('Metadata'),
      order: 20,
      component: ReceivedMetadata,
      accepts: isGrpc,
      useShown: useAnswered,
    },
    {
      id: 'grpc-trailers',
      title: () => t('Trailers'),
      order: 30,
      component: TrailersSection,
      accepts: isGrpc,
      useShown: useAnswered,
    },
    {
      id: 'grpc-network',
      title: () => t('Network'),
      order: 50,
      component: NetworkSection,
      accepts: isGrpc,
      useShown: useAnswered,
    },
  ],
};
