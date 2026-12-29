import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { ApiError, Envelope } from './api';
import { EngineError, type Transport } from './client';

/** Talks directly to the Rust side of this window. */
export function tauriTransport(): Transport {
  return {
    async call(workspace, method, params) {
      try {
        return await invoke('call', { workspace, method, params });
      } catch (error) {
        throw isApiError(error) ? new EngineError(error) : new Error(String(error));
      }
    },

    listen(handler) {
      const stopping = listen<Envelope>('engine', (message) => handler(message.payload));
      return () => void stopping.then((stop) => stop());
    },

    // It cannot be called `blob`, because WebKit reserves that name.
    blobUrl: (name) => convertFileSrc(name, 's1blob'),
  };
}

function isApiError(error: unknown): error is ApiError {
  return typeof error === 'object' && error !== null && 'code' in error && 'message' in error;
}
