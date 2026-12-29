import { useEffect, useState } from 'react';
import type { GrpcFieldShape, GrpcMessageShape, GrpcShape, GrpcValueShape } from '@/engine/api';
import { call } from '@/engine/client';

const known = new Map<string, GrpcShape>();

/** The shape of the input type, `null` while unread or without a definition. */
export function useShape(key: string | undefined, type: string | undefined): GrpcShape | null {
  const name = key && type ? `${key} ${type}` : null;
  const [read, setRead] = useState<{ name: string; shape: GrpcShape } | null>(null);
  useEffect(() => {
    if (!name || !key || !type || known.has(name)) return;
    let stale = false;
    // Failing to read only loses suggestions; the engine still checks the message when calling.
    call('grpc.shape', { key, type }).then(
      (shape) => {
        known.set(name, shape);
        if (!stale) setRead({ name, shape });
      },
      () => {},
    );
    return () => {
      stale = true;
    };
  }, [name, key, type]);
  if (!name) return null;
  return known.get(name) ?? (read?.name === name ? read.shape : null);
}

export const messageNamed = (shape: GrpcShape, name: string): GrpcMessageShape | undefined =>
  shape.messages.find((message) => message.name === name);

export const enumNamed = (shape: GrpcShape, name: string) =>
  shape.enums.find((one) => one.name === name);

/** Protobuf JSON accepts both the original name and the camelCase one. */
export const fieldNamed = (message: GrpcMessageShape, key: string): GrpcFieldShape | undefined =>
  message.fields.find((field) => field.name === key || field.jsonName === key);

/** The JSON form a value must take. */
export type Form = 'string' | 'bytes' | 'number' | 'bool' | 'enum' | 'object' | 'array' | 'any';

const WELL_KNOWN: Record<string, Form> = {
  Timestamp: 'string',
  Duration: 'string',
  FieldMask: 'string',
  StringValue: 'string',
  BytesValue: 'bytes',
  BoolValue: 'bool',
  DoubleValue: 'number',
  FloatValue: 'number',
  Int64Value: 'number',
  UInt64Value: 'number',
  Int32Value: 'number',
  UInt32Value: 'number',
  Struct: 'any',
  Value: 'any',
  ListValue: 'array',
  Any: 'any',
};

export function formOf(value: GrpcValueShape): Form {
  if (value.kind === 'enum') {
    return value.type === 'google.protobuf.NullValue' ? 'any' : 'enum';
  }
  if (value.kind === 'message') {
    const own = value.type.startsWith('google.protobuf.')
      ? WELL_KNOWN[value.type.slice('google.protobuf.'.length)]
      : undefined;
    return own ?? 'object';
  }
  if (value.type === 'bool') return 'bool';
  if (value.type === 'string') return 'string';
  return value.type === 'bytes' ? 'bytes' : 'number';
}

/** A place in the message: what type the value there has. */
export interface Slot {
  value: GrpcValueShape;
  list: boolean;
  map: boolean;
  field: GrpcFieldShape | null;
}

export const rootSlot = (shape: GrpcShape): Slot => ({
  value: { kind: 'message', type: shape.root },
  list: false,
  map: false,
  field: null,
});

export const fieldSlot = (field: GrpcFieldShape): Slot => ({
  value: field.value,
  list: field.repeated,
  map: field.mapKey !== null,
  field,
});

/** One step down: an object key, or `null` for an array element. */
export type Step = string | null;

export function slotAt(shape: GrpcShape, path: Step[]): Slot | null {
  let slot = rootSlot(shape);
  for (const step of path) {
    if (slot.map || slot.list) {
      if ((step === null) !== slot.list) return null;
      slot = { ...slot, map: false, list: false };
      continue;
    }
    if (step === null || slot.value.kind !== 'message' || formOf(slot.value) !== 'object') {
      return null;
    }
    const message = messageNamed(shape, slot.value.type);
    const field = message && fieldNamed(message, step);
    if (!field) return null;
    slot = fieldSlot(field);
  }
  return slot;
}

/** The type written as in .proto, for example `map<string, shop.v1.Item>`. */
export function typeText({ value, list, map, field }: Slot): string {
  if (map) return `map<${field?.mapKey}, ${value.type}>`;
  return list ? `repeated ${value.type}` : value.type;
}
