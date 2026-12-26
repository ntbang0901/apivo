import { useEffect } from 'react';
import { create } from 'zustand';
import type { DynamicVariable, VariableFunction } from '@/engine/api';
import { call } from '@/engine/client';

export type { DynamicVariable, VariableFunction };

interface Known {
  dynamic: DynamicVariable[];
  functions: VariableFunction[];
}

const useKnown = create<Known>(() => ({ dynamic: [], functions: [] }));

/** Những gì đã biết lúc này, cho nơi không phải là một khung vẽ. */
export const known = {
  get functions(): VariableFunction[] {
    return useKnown.getState().functions;
  },
};

let asked = false;

/** Hai danh sách nằm sẵn trong phần ruột nên chỉ hỏi một lần. */
function useAsk(): void {
  useEffect(() => {
    if (asked) return;
    asked = true;
    Promise.all([call('variables.dynamic'), call('variables.functions')])
      .then(([dynamic, functions]) =>
        useKnown.setState({ dynamic: dynamic ?? [], functions: functions ?? [] }),
      )
      .catch(() => {
        asked = false;
      });
  }, []);
}

/** Các biến có sẵn như `{{$guid}}`. */
export function useDynamicVariables(): DynamicVariable[] {
  useAsk();
  return useKnown(({ dynamic }) => dynamic);
}

/** Các hàm viết sau dấu `|`, như `{{token | base64}}`. */
export function useVariableFunctions(): VariableFunction[] {
  useAsk();
  return useKnown(({ functions }) => functions);
}
