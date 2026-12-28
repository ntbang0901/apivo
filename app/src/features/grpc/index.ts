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
import { english } from './english';
import { GrpcEditor } from './GrpcEditor';
import { MessageSection } from './message/MessageSection';
import { MetadataSection } from './sections/MetadataSection';
import { SettingsSection } from './sections/SettingsSection';
import { composedMessages, finishSending, say, sayChosen } from './sending';

const isGrpc = (kind: string) => kind === 'grpc';

const activeGrpc = () => {
  const id = activeItem();
  return id && docOf(id)?.doc.kind === 'grpc' ? id : null;
};

const running = (id: string | null) => (id ? useCalls.getState().running[id] : undefined);

export const startGrpc = (): string => newDraft(blankGrpc(), parentForNew(), { blank: true });

export const grpc: Feature = {
  id: 'grpc',
  english,
  commands: [
    {
      id: 'grpc.new',
      title: () => t('Request gRPC mới'),
      icon: Network,
      menu: ['file', 101],
      run: () => startGrpc(),
    },
    {
      id: 'grpc.finish',
      title: () => t('Kết thúc gửi'),
      icon: CheckCheck,
      enabled: () => running(activeGrpc())?.canSend ?? false,
      menu: ['request', 111],
      run: () => finishSending(activeGrpc() ?? ''),
    },
    {
      id: 'grpc.sendAll',
      title: () => t('Gửi hết các tin'),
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
      title: () => t('Tải lại định nghĩa'),
      icon: RotateCw,
      enabled: () => activeGrpc() !== null,
      menu: ['request', 210],
      run: () => readDefinition(activeGrpc() ?? '', { ask: true, refresh: true }),
    },
  ],
  creators: [
    {
      id: 'grpc',
      title: () => t('Request gRPC'),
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
      title: () => t('Request gRPC'),
      label: 'gRPC',
      blank: () => blankGrpc(),
      from: grpcFromRequest,
      go: {
        title: (id) => (running(id)?.canSend ? t('Gửi tin') : t('Gọi')),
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
      title: () => t('Định nghĩa'),
      order: 45,
      component: DefinitionSection,
      holds: ['definition'],
      accepts: isGrpc,
      useMark: (id) => useDefinitions((all) => Boolean(all[id]?.view?.problems.length)),
    },
    {
      id: 'settings',
      title: () => t('Cài đặt'),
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
      title: () => t('Các tin'),
      order: 5,
      component: StreamSection,
      accepts: isGrpc,
      useShown: useStreamShown,
    },
    {
      id: 'grpc-body',
      title: () => t('Phản hồi'),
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
      title: () => t('Mạng'),
      order: 50,
      component: NetworkSection,
      accepts: isGrpc,
      useShown: useAnswered,
    },
  ],
};
