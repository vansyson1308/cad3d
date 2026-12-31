// What README.md says the two programs do on a machine, and what they never do, held against their
// source: whoever changes one of these changes what a scanner may see, and the words there with it.

import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { join, relative } from 'node:path';
import test from 'node:test';

import { locked } from '../origin.mjs';

const ROOT = join(import.meta.dirname, '..', '..', '..');
const APPS = ['cad3d-mcp', 'cad3d-model', 'kinematics', 'lightdock', 'morph-one', 'parametric', 'plate-studio', 'synthesis'];
/** Crates whose root does not forbid it yet: none of their files may have a word of it. */
const UNSAID = ['kinematics', 'parametric', 'synthesis'];
/** Every source file that goes into the programs, by its path in the repository. */
const sources = new Map(['src', ...APPS.map((a) => join('apps', a, 'src'))].flatMap((dir) => readdirSync(join(ROOT, dir), { recursive: true, withFileTypes: true }))
  .filter((e) => e.isFile() && e.name.endsWith('.rs') && e.name !== 'tests.rs')
  .map((e) => {
    const at = join(e.parentPath, e.name);
    return [relative(ROOT, at).replaceAll('\\', '/'), readFileSync(at, 'utf8')];
  }));
const where = (what) => [...sources].filter(([, text]) => what.test(text)).map(([path]) => path);
const count = (path, what) => sources.get(path).match(what)?.length ?? 0;

test('it listens and calls on this machine alone, from one file', () => {
  const http = 'apps/plate-studio/src/http.rs';
  assert.deepEqual(where(/\b(TcpListener|TcpStream|UdpSocket)::|ToSocketAddrs|tokio::net/), [http]);
  // One that listens, one that asks another of these programs, one that wakes the first.
  assert.deepEqual([count(http, /TcpListener::bind\(/g), count(http, /TcpStream::connect(_timeout)?\(/g), count(http, /Ipv4Addr::LOCALHOST/g)], [1, 2, 3]);
  assert.equal(count(http, /UNSPECIFIED|0\.0\.0\.0/g), 0);
});

test('it starts the browser and the file manager, from one file, and nothing else', () => {
  const desk = 'apps/plate-studio/src/desk.rs';
  assert.deepEqual(where(/\bCommand::new\b|\bprocess::Command\b|\btokio::process\b/), [desk]);
  assert.deepEqual([...sources.get(desk).matchAll(/windows\(r?"([^"]+)"\)|show\("([^"]+)", &\[|^ +"([a-z-]+)"\.into\(\)$/gm)].map((m) => m[1] ?? m[2] ?? m[3]).sort(), ['System32\\rundll32.exe', 'explorer.exe', 'open', 'open', 'xdg-open', 'xdg-open']);
  assert.deepEqual(where(/\bdesk::(browser|folder)\(/).sort(), ['apps/plate-studio/src/main.rs', 'apps/plate-studio/src/server.rs']);
});

test('none of its own code calls Windows but through the standard library and the crates', () => {
  const roots = [...sources].filter(([path]) => /^(src|apps\/[^/]+\/src)\/(lib|main)\.rs$/.test(path));
  assert.equal(roots.length, 1 + APPS.length + 1);
  const without = roots.filter(([, text]) => !/^#!\[forbid\(unsafe_code\)\]$/m.test(text)).map(([path]) => path);
  assert.deepEqual(without, UNSAID.map((a) => `apps/${a}/src/lib.rs`));
  const used = [...sources].filter(([path]) => UNSAID.some((a) => path.startsWith(`apps/${a}/src/`)));
  assert.ok(used.length > 20);
  for (const [path, text] of used) assert.doesNotMatch(text, /\bunsafe\b|\bextern\b/, path);
});

test('the list of crates above is that of the folder: a new one is not left out of what is held here', () => {
  const there = readdirSync(join(ROOT, 'apps'), { withFileTypes: true }).filter((d) => d.isDirectory() && existsSync(join(ROOT, 'apps', d.name, 'Cargo.toml'))).map((d) => d.name).sort();
  assert.deepEqual(APPS, there);
});

test('no crate that asks the internet, updates a program, or touches the registry or the services', () => {
  const names = locked(readFileSync(join(ROOT, 'apps', 'Cargo.lock'), 'utf8').replaceAll('\r\n', '\n')).map((p) => p.name);
  assert.ok(names.includes('tokio'));
  assert.deepEqual(names.filter((n) => /^(hyper|reqwest|ureq|curl|h2|h3|quinn|isahc|attohttpc|minreq|rustls|native-tls|openssl|schannel|tungstenite|self_update|self-replace|winreg|windows-registry|windows-service|auto-launch|runas|winapi)(-.*|_.*)?$/.test(n)), []);
});
