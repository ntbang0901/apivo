import { useEffect } from 'react';
import { create } from 'zustand';
import type { GrpcDefinitionView, GrpcMethod } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { docOf, useDoc } from '@/state/docs';
import { useEnvironment } from '@/state/environments';
import { onEngine } from '@/state/events';
import { useParent } from '@/state/inherited';
import { placeOf } from '@/state/send';
import { useActiveEnvironment, useVariables } from '@/state/variables';

export interface Definition {
  view: GrpcDefinitionView | null;
  loading: boolean;
  /** Không đọc được, ví dụ mất kết nối với phần ruột. */
  failed: string | null;
}

const NONE: Definition = { view: null, loading: false, failed: null };

/** Định nghĩa protobuf đang dùng cho từng tab gRPC. */
export const useDefinitions = create<Record<string, Definition>>(() => ({}));

const latest = new Map<string, number>();
const asking = new Map<string, { of: string; done: Promise<void> }>();

/** Những gì người dùng soạn làm câu trả lời của server đổi. */
function inputsOf(id: string): string {
  const doc = docOf(id)?.doc;
  if (doc?.kind !== 'grpc') return '';
  return JSON.stringify([doc.url, doc.definition, doc.options.serverName]);
}

interface How {
  /** Chưa giữ bản nào thì hỏi server. */
  ask?: boolean;
  /** Bỏ bản đã giữ. */
  refresh?: boolean;
  /** App tự hỏi, không phải người dùng bấm. */
  auto?: boolean;
}

export async function readDefinition(id: string, how: How = {}): Promise<void> {
  if (how.ask) {
    const done = read(id, how);
    asking.set(id, { of: inputsOf(id), done });
    return done;
  }
  // Đọc bản đã giữ lúc đang hỏi server mà không đợi thì câu trả lời của server bị bỏ.
  const pending = asking.get(id);
  if (pending && pending.of === inputsOf(id)) await pending.done;
  return read(id, how);
}

async function read(id: string, how: How): Promise<void> {
  const doc = docOf(id)?.doc;
  if (doc?.kind !== 'grpc') return;
  const { kind: _, ...grpc } = doc;
  const turn = (latest.get(id) ?? 0) + 1;
  latest.set(id, turn);
  const before = useDefinitions.getState()[id] ?? NONE;
  useDefinitions.setState({ [id]: { ...before, loading: true } });
  try {
    const request = { doc: grpc, ...placeOf(id) };
    const view = await call('grpc.definition', { request, ...how });
    if (latest.get(id) !== turn) return;
    useDefinitions.setState({
      [id]: { view: keepReason(before.view, view, how), loading: false, failed: null },
    });
  } catch (error) {
    if (latest.get(id) !== turn) return;
    useDefinitions.setState({ [id]: { ...before, loading: false, failed: errorMessage(error) } });
  }
}

/** Đọc lại bản đã giữ không được xóa mất câu nói vì sao lần hỏi server vừa rồi hỏng. */
function keepReason(
  before: GrpcDefinitionView | null,
  view: GrpcDefinitionView,
  { ask }: How,
): GrpcDefinitionView {
  if (ask || view.error || view.services.length || !before?.error) return view;
  return { ...view, error: before.error, ...(before.hint && { hint: before.hint }) };
}

export const methodsOf = (view: GrpcDefinitionView | null | undefined): GrpcMethod[] =>
  view?.services.flatMap((service) => service.methods) ?? [];

const TYPING = 300;

/**
 * Định nghĩa của tab, đọc lại khi địa chỉ, nguồn định nghĩa, biến hay môi trường đổi. Chỉ đọc bản
 * đã giữ và file trên máy; hỏi server là việc của {@link readDefinition} với `ask`.
 */
export function useDefinition(id: string): Definition {
  const doc = useDoc<'grpc'>(id);
  const parent = useParent(id);
  const variables = useVariables(parent);
  const environment = useActiveEnvironment();
  const careful = useEnvironment(environment)?.careful;
  const key = JSON.stringify([
    doc?.url,
    doc?.definition,
    doc?.options.serverName,
    parent,
    environment,
    careful,
    variables.map((variable) => [variable.name, variable.value]),
  ]);
  const isKnown = doc !== undefined;
  // biome-ignore lint/correctness/useExhaustiveDependencies: `key` gói những gì làm câu trả lời đổi
  useEffect(() => {
    if (!isKnown) return;
    const known = useDefinitions.getState()[id];
    const timer = setTimeout(() => void readDefinition(id), known ? TYPING : 0);
    // File .proto có thể vừa được sửa ở app khác.
    const again = () => void readDefinition(id);
    window.addEventListener('focus', again);
    const stop = onEngine('itemsChanged', again);
    return () => {
      clearTimeout(timer);
      window.removeEventListener('focus', again);
      stop();
    };
  }, [id, key, isKnown]);
  return useDefinitions((all) => all[id] ?? NONE);
}
