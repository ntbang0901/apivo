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

/** What is known right now, for places that are not a rendered view. */
export const known = {
  get functions(): VariableFunction[] {
    return useKnown.getState().functions;
  },
};

let asked = false;

/** The two lists ship with the engine, so they are asked for only once. */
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

/** Built-in variables like `{{$guid}}`. */
export function useDynamicVariables(): DynamicVariable[] {
  useAsk();
  return useKnown(({ dynamic }) => dynamic);
}

/** Functions written after `|`, such as `{{token | base64}}`. */
export function useVariableFunctions(): VariableFunction[] {
  useAsk();
  return useKnown(({ functions }) => functions);
}
