import type { ChatNotice, ChatStop, ToolLine, TurnLimits } from '@/engine/api';
import { t } from '@/i18n';
import { visible } from '@/ui/visible';

/** How an app tool is written in what agents report. */
const OURS = /^(mcp__apivo__|mcp_apivo_|apivo__|apivo_|apivo\.|apivo\/)/;

export type Group = 'read' | 'edit' | 'send' | 'run' | 'other';

const ownName = (call: ToolLine): string | null =>
  call.name && OURS.test(call.name) ? call.name.replace(OURS, '') : null;

export function groupOf(call: ToolLine): Group {
  switch (ownName(call)) {
    case 'workspace':
    case 'guide':
    case 'find':
    case 'read':
    case 'variables':
    case 'list_results':
    case 'read_result':
    case 'compare_spec':
      return 'read';
    case 'create':
    case 'apply_spec':
    case 'edit':
    case 'move':
    case 'delete':
    case 'replace_text':
    case 'set_variables':
    case 'settings':
    case 'undo':
      return 'edit';
    case 'send_request':
      return 'send';
    case 'run_tests':
      return 'run';
  }
  if (call.kind === 'read' || call.kind === 'search') return 'read';
  if (call.kind === 'edit' || call.kind === 'delete' || call.kind === 'move') return 'edit';
  return call.kind === 'execute' ? 'run' : 'other';
}

/** What a tool call does: the app's words for its own tools, the agent's title for the rest. */
export function toolWords(call: ToolLine): string {
  switch (ownName(call)) {
    case 'workspace':
      return t('Look at the workspace');
    case 'guide':
      return t('Read the guide');
    case 'find':
      return t('Search');
    case 'read':
      return t('Read§tool');
    case 'variables':
      return t('Read variables');
    case 'list_results':
      return t('List results');
    case 'read_result':
      return t('Read a result');
    case 'compare_spec':
      return t('Compare with the specification');
    case 'apply_spec':
      return t('Apply the specification');
    case 'create':
      return t('Create');
    case 'edit':
      return t('Edit§tool');
    case 'move':
      return t('Move§tool');
    case 'delete':
      return t('Delete§tool');
    case 'replace_text':
      return t('Replace text');
    case 'set_variables':
      return t('Set variables');
    case 'send_request':
      return t('Send§tool');
    case 'run_tests':
      return t('Run tests');
    case 'settings':
      return t('Settings');
    case 'undo':
      return t('Undo');
    default:
      // The agent's words, which may hold anything.
      return visible(call.title || call.name || t('Tool'));
  }
}

/** The one item a call of an app tool works on, when it names one. */
export function itemOf(call: ToolLine): string | null {
  if (!ownName(call)) return null;
  const input = call.input as
    | {
        id?: unknown;
        ids?: unknown[];
        items?: unknown[];
        changes?: { id?: unknown }[];
        collection?: unknown;
      }
    | undefined;
  const id =
    input?.id ??
    input?.ids?.[0] ??
    input?.items?.[0] ??
    input?.changes?.[0]?.id ??
    input?.collection;
  return typeof id === 'string' ? id : null;
}

/** "Read 6 items, edited 2, 1 failed", for a run of calls folded into one line. */
export function summary(calls: ToolLine[]): string {
  const counts: Record<Group, number> = { read: 0, edit: 0, send: 0, run: 0, other: 0 };
  // A call the app turned down sent or changed nothing, and would read as more than the turn may do.
  const done = calls.filter((call) => call.status !== 'failed');
  for (const call of done) counts[groupOf(call)] += 1;
  const failed = calls.length - done.length;
  const words = {
    read: (count: number) => t('read {count} {count:item|items}', { count }),
    edit: (count: number) => t('edited {count}', { count }),
    send: (count: number) => t('sent {count} {count:request|requests}', { count }),
    run: (count: number) => t('ran {count} {count:time|times}', { count }),
    other: (count: number) => t('used {count} {count:tool|tools}', { count }),
  };
  const said = (Object.keys(words) as Group[])
    .filter((group) => counts[group])
    .map((group) => words[group](counts[group]))
    .concat(failed ? t('{count} failed', { count: failed }) : [])
    .join(', ');
  return said.charAt(0).toUpperCase() + said.slice(1);
}

/** What a button of the app allowed the turn it started. */
export function limitWords({ sends, safeOnly }: TurnLimits): string {
  if (!sends) return t('Sends nothing');
  if (safeOnly) return t('Read-only requests, up to {count}', { count: sends });
  return t('Up to {count} {count:send|sends}', { count: sends });
}

export function stopWords(stop: ChatStop): string | null {
  switch (stop) {
    case 'done':
      return null;
    case 'stopped':
      return t('Stopped');
    case 'limit':
      return t("Stopped at the model's limit");
    case 'declined':
      return t('The model declined to answer');
    case 'failed':
      return t("The turn didn't finish");
  }
}

export function noticeWords(notice: ChatNotice, agent: string): string {
  switch (notice) {
    case 'exited':
      return t('{agent} closed unexpectedly.', { agent });
    case 'tooLong':
      return t('{agent} sent a message too large to read, so it was stopped.', { agent });
    case 'tooFast':
      return t('{agent} sent messages too fast, so it was stopped.', { agent });
    case 'notProtocol':
      return t('{agent} stopped speaking the agent protocol, so it was stopped.', { agent });
    case 'version':
      return t('This version of {agent} speaks a protocol the app does not. Update one of them.', {
        agent,
      });
    case 'silent':
      return t("{agent} didn't answer in time.", { agent });
    case 'refused':
      return t('{agent} reported an error.', { agent });
    case 'signIn':
      return t('Sign in to {agent} in your terminal, then try again.', { agent });
    case 'startFailed':
      return t("{agent} couldn't be started.", { agent });
    case 'gone':
      return t("{agent} can't reopen this conversation.", { agent });
    case 'forced':
      return t('{agent} was forced to quit.', { agent });
  }
}

/** The agent's own question, said so it cannot pass for one of the app's. */
export function asksWords(call: ToolLine, agent: string): string {
  switch (call.kind) {
    case 'execute':
      return t('{agent} asks to run a command on your computer', { agent });
    case 'edit':
    case 'delete':
    case 'move':
      return t('{agent} asks to change files on your computer', { agent });
    default:
      return t('{agent} asks for your permission', { agent });
  }
}

/** The command an agent wants to run, when its question carries one. */
export function commandOf(call: ToolLine): string | null {
  const input = call.input as { command?: unknown } | undefined;
  const command = input?.command;
  if (typeof command === 'string') return command;
  return Array.isArray(command) ? command.join(' ') : null;
}
