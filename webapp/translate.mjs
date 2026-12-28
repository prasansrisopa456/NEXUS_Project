// The Thai of the pages that are made from the repository: design documents,
// the guide and API of `std`, and the packages. Each English source has one
// file in th/, under the same path:
//
//   docs/00-positioning.md      -> th/docs/00-positioning.md
//   std/README.md               -> th/std/README.md
//   `nexus doc std/net.nx`      -> th/api/std/net.md
//
// In a Thai file every fenced block of code is one line, `@@code@@`, which
// the build fills from the English, so that code cannot drift. The first
// line names the English text that was translated; a change of it makes the
// check fail until the Thai has been brought up to date.
//
//   node translate.mjs list                 what is missing or out of date
//   node translate.mjs skeleton <key> [to]  the English with the code taken out
//   node translate.mjs check [key ...]      compare the Thai with the English
//   node translate.mjs stamp <key ...>      record that they now match
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { Marked } from 'marked';

const web = dirname(fileURLToPath(import.meta.url));
const PLACE = '@@code@@';

const walk = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)]));

/** Every English source, by key, as a function that reads it. */
export function sources(repo, nexus) {
  const read = (path) => () => readFileSync(join(repo, path), 'utf8');
  // What the site shows of `nexus doc`: from the first group of declarations.
  const doc = (args, dir) => () => {
    const text = execFileSync(nexus, ['doc', ...args], { cwd: join(repo, dir), encoding: 'utf8', env: { ...process.env, NEXUS_STD: join(repo, 'std') } });
    const at = text.search(/^### /m);
    return at < 0 ? '' : text.slice(at);
  };
  const all = new Map();
  for (const file of readdirSync(join(repo, 'docs')).filter((f) => f.endsWith('.md'))) all.set(`docs/${file}`, read(`docs/${file}`));
  all.set('std/README.md', read('std/README.md'));
  for (const path of walk(join(repo, 'std')).filter((f) => f.endsWith('.nx') && !f.endsWith('_test.nx'))) {
    const module = relative(join(repo, 'std'), path).slice(0, -3);
    if (module !== 'lib') all.set(`api/std/${module}.md`, doc([`std/${module}.nx`], '.'));
  }
  for (const name of readdirSync(join(repo, 'packages'))) {
    all.set(`packages/${name}/README.md`, read(`packages/${name}/README.md`));
    all.set(`api/packages/${name}.md`, doc([], `packages/${name}`));
  }
  return all;
}

// The fenced blocks of a text, each as its own lines, fences among them,
// and the text with each replaced by one line.
function cut(text) {
  const blocks = [];
  const out = [];
  let fence = null, held = [];
  for (const line of text.split('\n')) {
    if (fence) {
      held.push(line);
      const close = line.trim();
      if (close.startsWith(fence) && /^(`+|~+)$/.test(close)) {
        blocks.push(held.join('\n'));
        fence = null;
      }
      continue;
    }
    const open = line.match(/^(\s*)(`{3,}|~{3,})/);
    if (open) {
      fence = open[2];
      held = [line];
      out.push(open[1] + PLACE);
    } else out.push(line);
  }
  if (fence) blocks.push(held.join('\n'));
  return { blocks, text: out.join('\n') };
}

export const skeleton = (english) => cut(english).text;
const hash = (english) => createHash('sha256').update(english).digest('hex').slice(0, 16);
const STAMP = /^<!-- source: ([0-9a-f]{16}) -->\n/;

/** The Thai text with the code of the English in it. */
export function assemble(english, thai, key) {
  const { blocks } = cut(english);
  let next = 0;
  const text = thai.replace(STAMP, '').split('\n').map((line) => (line.trim() === PLACE ? blocks[next++] : line)).join('\n');
  if (next !== blocks.length) throw new Error(`th/${key}: ${next} lines of ${PLACE}, the source has ${blocks.length} blocks of code`);
  return text;
}

/** The Thai of `key`, ready to render. */
export function thai(key, english) {
  if (!english.trim()) return '';
  const path = join(web, 'th', key);
  if (!existsSync(path)) throw new Error(`no Thai of ${key}: translate it into webapp/th/${key}`);
  return assemble(english, readFileSync(path, 'utf8'), key);
}

// What the two must have in common, and each block of prose in order.
function shape(text) {
  const marked = new Marked({ gfm: true });
  const out = { blocks: [], headings: [], code: [], tables: [], items: 0, links: [], spans: new Set(), numbers: new Set(), prose: [] };
  const plain = (tokens) => (tokens ?? []).map((t) => (t.type === 'codespan' ? ' ' : t.tokens ? plain(t.tokens) : t.text ?? ' ')).join('');
  const inline = (tokens) => {
    for (const t of tokens ?? []) {
      if (t.type === 'link' || t.type === 'image') out.links.push(t.href);
      if (t.type === 'codespan') out.spans.add(t.text);
      inline(t.tokens);
    }
  };
  const say = (kind, tokens) => {
    inline(tokens);
    const words = plain(tokens);
    out.prose.push({ kind, words });
    for (const n of words.match(/\d+(?:[.,]\d+)*/g) ?? []) out.numbers.add(n);
  };
  const visit = (tokens, top) => {
    for (const t of tokens) {
      if (t.type === 'space') continue;
      if (top) out.blocks.push(t.type);
      if (t.type === 'heading') { out.headings.push(t.depth); say('heading', t.tokens); }
      else if (t.type === 'code') out.code.push(t.text);
      else if (t.type === 'table') {
        out.tables.push(`${t.rows.length}x${t.header.length}`);
        for (const c of [...t.header, ...t.rows.flat()]) say('cell', c.tokens);
      } else if (t.type === 'list') { out.items += t.items.length; for (const item of t.items) visit(item.tokens, false); }
      else if (t.type === 'blockquote') visit(t.tokens, false);
      else if (t.tokens) say('text', t.tokens);
    }
  };
  visit(marked.lexer(text), true);
  return out;
}

const THAI = /[\u0e00-\u0e7f]/;
const english = (words) => words.match(/[A-Za-z]{2,}/g) ?? [];
const short = (words) => words.replace(/\s+/g, ' ').trim().slice(0, 70);

/** What is wrong with a Thai text, as lines to read. */
export function compare(source, translated) {
  const a = shape(source), b = shape(translated);
  const problems = [];
  const same = (what, x, y) => {
    if (JSON.stringify(x) === JSON.stringify(y)) return true;
    let at = 0;
    while (at < x.length && JSON.stringify(x[at]) === JSON.stringify(y[at])) at++;
    problems.push(`${what} differ from the source (${x.length} there, ${y.length} here), first at number ${at + 1}: ${JSON.stringify(x[at])} / ${JSON.stringify(y[at])}`);
    return false;
  };
  same('the blocks', a.blocks, b.blocks);
  same('the headings (depths)', a.headings, b.headings);
  same('the blocks of code', a.code, b.code);
  same('the tables (rows x columns)', a.tables, b.tables);
  if (a.items !== b.items) problems.push(`the source has ${a.items} list items, here ${b.items}`);
  same('the link targets', [...a.links].sort(), [...b.links].sort());
  const lost = [...a.spans].filter((s) => !b.spans.has(s));
  if (lost.length) problems.push(`inline code of the source that is not here: ${lost.slice(0, 8).map((s) => `\`${s}\``).join(' ')}`);
  const numbers = [...a.numbers].filter((n) => !b.numbers.has(n));
  if (numbers.length) problems.push(`numbers of the source that are not here: ${numbers.slice(0, 8).join(' ')}`);
  for (const [at, p] of b.prose.entries()) {
    // Names of things are English in Thai too; a sentence is not. A
    // heading of one name, as `set_if_absent`, is not three words.
    if (p.kind === 'heading' && /^\s*[\w.]+\s*$/.test(p.words)) continue;
    if (!THAI.test(p.words) && english(p.words).length >= (p.kind === 'cell' ? 4 : p.kind === 'heading' ? 3 : 5)) {
      if (a.prose[at]?.words === p.words && p.kind === 'cell' && /^[^a-z]*$/.test(p.words)) continue;
      problems.push(`not translated: "${short(p.words)}"`);
    }
  }
  if (a.prose.length === b.prose.length) {
    for (const [at, p] of a.prose.entries()) {
      const there = p.words.trim().length, here = b.prose[at].words.trim().length;
      if (there > 200 && here < there * 0.4) problems.push(`much shorter than the source (${here} of ${there} characters), something was left out: "${short(p.words)}"`);
    }
  }
  return problems;
}

/** Every problem of one key, or of every source when none is named. */
export function problems(repo, nexus, keys) {
  const all = sources(repo, nexus);
  const found = [];
  for (const key of keys?.length ? keys : all.keys()) {
    if (!all.has(key)) { found.push(`${key}: no such source`); continue; }
    const source = all.get(key)();
    if (!source.trim()) continue;
    const path = join(web, 'th', key);
    if (!existsSync(path)) { found.push(`${key}: not translated (webapp/th/${key})`); continue; }
    const text = readFileSync(path, 'utf8');
    try {
      for (const problem of compare(source, assemble(source, text, key))) found.push(`${key}: ${problem}`);
    } catch (error) {
      found.push(`${key}: ${error.message}`);
    }
    if (!keys?.length && text.match(STAMP)?.[1] !== hash(source)) found.push(`${key}: the source has changed since it was translated; bring webapp/th/${key} up to date, then \`node translate.mjs stamp ${key}\``);
  }
  if (!keys?.length && existsSync(join(web, 'th'))) {
    for (const path of walk(join(web, 'th')).filter((f) => f.endsWith('.md'))) {
      const key = relative(join(web, 'th'), path);
      if (key !== 'GLOSSARY.md' && !all.has(key)) found.push(`th/${key}: its source is gone`);
    }
  }
  return found;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? '').href) {
  const repo = process.env.NEXUS_REPO ?? resolve(web, '..');
  const nexus = process.env.NEXUS ?? join(repo, 'target/release/nexus');
  const [command, ...rest] = process.argv.slice(2);
  const all = sources(repo, nexus);
  const need = (key) => {
    if (!all.has(key)) throw new Error(`no such source: ${key}`);
    return all.get(key)();
  };
  if (command === 'list') {
    for (const [key, read] of all) {
      const source = read();
      if (!source.trim()) continue;
      const path = join(web, 'th', key);
      const state = !existsSync(path) ? 'missing' : readFileSync(path, 'utf8').match(STAMP)?.[1] === hash(source) ? 'ok' : 'changed';
      console.log(`${state}\t${Buffer.byteLength(skeleton(source))}\t${key}`);
    }
  } else if (command === 'skeleton') {
    const text = skeleton(need(rest[0]));
    if (rest[1]) writeFileSync(rest[1], text);
    else process.stdout.write(text);
  } else if (command === 'stamp') {
    for (const key of rest) {
      const path = join(web, 'th', key);
      writeFileSync(path, `<!-- source: ${hash(need(key))} -->\n${readFileSync(path, 'utf8').replace(STAMP, '')}`);
    }
  } else if (command === 'check') {
    const found = problems(repo, nexus, rest);
    console.log(found.length ? found.join('\n') : 'ok');
    process.exit(found.length ? 1 : 0);
  } else {
    console.error('usage: node translate.mjs list | skeleton <key> [to] | check [key ...] | stamp <key ...>');
    process.exit(2);
  }
}
