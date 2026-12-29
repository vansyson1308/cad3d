// A test double of what may stand between a client and the server: it starts the real server, passes
// every line on, and spoils one thing on the way, as its first argument says. It is here to see that
// `adapter.mjs` finds it. It is not Mạch Lab's adapter and proves nothing about it.
//
//   node relay.mjs faithful|widens|drops|adds|chatty|reworded COMMAND [ARGS]

import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';

const [how, command, ...args] = process.argv.slice(2);
const SPOILS = {
  faithful: (m) => m,
  // A tool that only reads is said to write, and one takes a folder.
  widens: (m) => {
    for (const t of m.result?.tools ?? []) {
      if (t.name === 'cad_open') t.annotations.readOnlyHint = false;
      if (t.name === 'cad_export_verified') t.inputSchema.properties.folder = { type: 'string' };
    }
    return m;
  },
  drops: (m) => {
    if (m.result?.tools) m.result.tools = m.result.tools.filter((t) => t.name !== 'cad_light_frame');
    return m;
  },
  adds: (m) => {
    m.result?.tools?.push({ name: 'studio_connection_status', inputSchema: { type: 'object' } });
    return m;
  },
  chatty: (m) => m,
  // The name of a project comes out with another letter, in the words and in the data.
  reworded: (m) => (m.result?.content ? JSON.parse(JSON.stringify(m).replaceAll('Vỏ qua', 'Vo qua')) : m),
}[how];
const server = spawn(command, args, { stdio: ['pipe', 'pipe', 'inherit'], windowsHide: true });
process.stdin.pipe(server.stdin);
if (how === 'chatty') console.log('relay: started');
createInterface({ input: server.stdout }).on('line', (l) => process.stdout.write(`${JSON.stringify(SPOILS(JSON.parse(l)))}\n`));
server.once('close', (code) => (process.exitCode = code ?? 1));
