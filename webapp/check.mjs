// Holds the site to the repository. Run after `build.mjs`:
//   1. every program in examples/ gives the output the pages show;
//   2. the command page has every command of the compiler;
//   3. every link and anchor inside the site leads somewhere;
//   4. no page has inline script or style, which the headers forbid;
//   5. every document, guide, and API has its Thai, of the text as it is.
import { execFileSync, spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { COMMANDS } from './src/pages/cli.mjs';
import { problems as untranslated } from './translate.mjs';

const web = dirname(fileURLToPath(import.meta.url));
const repo = process.env.NEXUS_REPO ?? resolve(web, '..');
const nexus = process.env.NEXUS ?? join(repo, 'target/release/nexus');
const dist = join(web, 'dist');
const examples = join(web, 'examples');
const problems = [];

const expected = (name, ext) => (existsSync(join(examples, `${name}.${ext}`)) ? readFileSync(join(examples, `${name}.${ext}`), 'utf8') : null);
for (const file of readdirSync(examples).filter((f) => f.endsWith('.nx'))) {
  const name = file.slice(0, -3);
  const out = expected(name, 'out');
  const err = expected(name, 'err');
  const command = name === 'testing' ? 'test' : out === null && err === null ? 'check' : 'run';
  const run = spawnSync(nexus, [command, file], { cwd: examples, encoding: 'utf8', timeout: 120_000 });
  const all = run.stdout + run.stderr;
  if (err !== null) {
    if (run.status === 0 || !all.includes(err.trim())) problems.push(`${file}: expected the error "${err.trim()}", got:\n${all}`);
  } else if (out !== null) {
    // A program that stops on a failed check shows the reason as its last line.
    const stops = out.includes('panic:');
    const got = stops ? run.stdout + run.stderr : run.stdout;
    if (got !== out || run.status !== (stops ? 101 : 0)) problems.push(`${file}: expected ${JSON.stringify(out)}, got ${JSON.stringify(got)} (exit ${run.status})`);
  } else if (run.status !== 0) problems.push(`${file}: ${command} failed:\n${all}`);
}

const usage = spawnSync(nexus, [], { encoding: 'utf8' }).stderr;
const real = [...usage.matchAll(/^ {2}nexus ([a-z-]+)/gm)].map((m) => m[1]);
const listed = COMMANDS.map(([name]) => name);
if (!real.length) problems.push('the compiler printed no usage');
for (const name of real) if (!listed.includes(name)) problems.push(`command page lacks \`nexus ${name}\``);
for (const name of listed) if (!real.includes(name)) problems.push(`command page has \`nexus ${name}\`, which the compiler lacks`);

const walk = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)]));
const pages = new Map(walk(dist).filter((f) => f.endsWith('.html')).map((f) => ['/' + relative(dist, f).replace(/index\.html$/, ''), readFileSync(f, 'utf8')]));
const ids = new Map([...pages].map(([url, html]) => [url, new Set([...html.matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]))]));
let links = 0;
for (const [url, html] of pages) {
  const seen = new Set();
  for (const [, id] of html.matchAll(/\sid="([^"]+)"/g)) {
    if (seen.has(id)) problems.push(`${url}: the id "${id}" is there twice`);
    seen.add(id);
  }
  if (/<script(?![^>]*\ssrc=)[^>]*>|<[^>]+\sstyle=|<style[\s>]|<[^>]+\son\w+=/.test(html.replace(/<pre[\s\S]*?<\/pre>/g, ''))) problems.push(`${url}: inline script or style`);
  for (const [, target] of html.matchAll(/<(?:a|link|script)\s[^>]*?(?:href|src)="([^"]*)"/g)) {
    if (/^(https?:|mailto:)/.test(target)) continue;
    links += 1;
    const [path, hash] = target.split('#');
    const to = path === '' ? url : path;
    if (!pages.has(to) && !existsSync(join(dist, to))) problems.push(`${url}: broken link ${target}`);
    else if (hash && pages.has(to) && !ids.get(to).has(decodeURIComponent(hash))) problems.push(`${url}: no anchor for ${target}`);
  }
}
for (const lang of ['en', 'th']) {
  for (const entry of JSON.parse(readFileSync(join(dist, `assets/search-${lang}.json`), 'utf8'))) {
    const [path, hash] = entry.u.split('#');
    if (!pages.has(path) || (hash && !ids.get(path).has(hash))) problems.push(`search (${lang}): "${entry.t}" points at ${entry.u}`);
  }
}

problems.push(...untranslated(repo, nexus));

if (problems.length) {
  console.error([...new Set(problems)].slice(0, 60).join('\n'));
  console.error(`\n${problems.length} problems`);
  process.exit(1);
}
console.log(`ok: ${readdirSync(examples).filter((f) => f.endsWith('.nx')).length} programs, ${real.length} commands, ${pages.size} pages, ${links} internal links`);
