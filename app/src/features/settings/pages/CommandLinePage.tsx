import { Copy, SquareTerminal } from 'lucide-react';
import { useEffect } from 'react';
import { COMMAND } from '@/brand/name';
import { typeInTerminal } from '@/features/parts/typeInTerminal';
import { t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { check, useCommandLine } from '../commandLine';
import { Group, Line } from '../Line';
import { CommandActions, CommandFix, describe } from './commandLineParts';

const EXAMPLES: { command: string; what: () => string }[] = [
  {
    command: `${COMMAND} open .`,
    what: () => t('Opens the current folder in the app. “{cli} .” is a shorter way.'),
  },
  {
    command: `${COMMAND} send https://example.com`,
    what: () => t('Sends a request and prints the response.'),
  },
  {
    command: `${COMMAND} run collection.json`,
    what: () =>
      t('Runs a Postman collection file. It fails when a test fails, so you can use it in CI.'),
  },
  { command: `${COMMAND} --help`, what: () => t('Shows every command and option.') },
];

export function CommandLinePage() {
  const info = useCommandLine((state) => state.info);
  useEffect(() => {
    if (useCommandLine.getState().info === undefined) void check();
  }, []);
  return (
    <>
      <p>{t('Send requests, run collections and open workspaces right from the terminal.')}</p>
      <Group>
        <Line title={t('The {cli} command for your terminal')} hint={describe(info)}>
          <CommandActions info={info} />
        </Line>
        {info?.fix && info.state !== 'absent' && <CommandFix command={info.fix} />}
      </Group>
      <Group title={t('A few commands to start with')}>
        {EXAMPLES.map(({ command, what }) => (
          <Line key={command} title={command} hint={what()} mono>
            <IconButton
              label={t('Type in the terminal: {command}', { command })}
              icon={SquareTerminal}
              onClick={() => typeInTerminal(command)}
            />
            <IconButton
              label={t('Copy: {command}', { command })}
              icon={Copy}
              onClick={() => void copyText(command)}
            />
          </Line>
        ))}
      </Group>
    </>
  );
}
