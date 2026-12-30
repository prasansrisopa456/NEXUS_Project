// Pages made from the repository itself: design documents, the guide and
// API of the standard library, and the packages.
import { readFileSync, readdirSync } from 'node:fs';
import { join, relative } from 'node:path';
import { execFileSync } from 'node:child_process';
import { esc, slug, table, note, href, REPO } from '../ui.mjs';
import { markdown } from '../markdown.mjs';
import { thai } from '../../translate.mjs';

// Design documents by group, each with a line in Thai. A document that is
// not listed fails the build.
const GROUPS = [
  ['Start here', 'เริ่มอ่าน', [
    ['00-positioning', 'กลุ่มเป้าหมาย สมมติฐานหลัก และเกณฑ์ที่จะหยุดโครงการ'],
    ['20-v0.1-scope', 'สามระยะแรก สิ่งที่สร้างแล้ว และสิ่งที่ยังขาด'],
    ['23-tutorial-for-go-developers', 'กฎของภาษาสำหรับคนที่รู้จัก Go พร้อมแบบฝึกหัด'],
  ]],
  ['Language', 'ตัวภาษา', [
    ['02-language-specification', 'ข้อเสนอด้านไวยากรณ์และความหมาย'],
    ['03-type-system', 'ชนิดข้อมูล generic การอนุมาน และ effect'],
    ['04-memory-safety', 'ความเป็นเจ้าของ region และหน่วยความจำที่มีตัวจัดการ'],
    ['05-concurrency', 'task, actor และ structured concurrency'],
    ['25-concurrency-threads', 'thread, mutex, channel และการสั่งหยุด ตามที่สร้างจริง'],
    ['26-failure-isolation', 'ความผิดพลาดที่ไม่ทำให้โปรแกรมหยุดทั้งตัว ตามที่สร้างจริง'],
    ['29-waiting-connections', 'การส่งข้อมูลหาการเชื่อมต่อที่รออยู่ ตามที่สร้างจริง'],
    ['30-websocket-pubsub', 'WebSocket และ publish/subscribe: ค่าเริ่มต้นด้านความปลอดภัย สิ่งที่ตรวจแล้ว และผลวัด'],
    ['31-light-tasks', 'task ที่ใช้ thread ร่วมกัน: เอกสารออกแบบ ผลวัด เงื่อนไขหยุด และสี่ขั้นที่สร้างแล้ว'],
    ['33-http2', 'HTTP/2: server และ client บนไลบรารี nghttp2 ทั้งแบบมีและไม่มี TLS ขีดจำกัดและที่มา ผลของ h2spec และการวัดเทียบกับ Go'],
    ['34-running-it', 'การดูแลระบบ ตามที่สร้างจริง: มองเข้าไปในโปรแกรมที่กำลังรัน ตามรอย request และเปลี่ยนรุ่นโดยไม่ตัดการเชื่อมต่อ'],
  ]],
  ['Compiler and runtime', 'Compiler และ runtime', [
    ['06-compiler-and-ir', 'frontend, IR, การ optimize และ backend'],
    ['07-runtime', 'ส่วนประกอบของ runtime และรูปแบบการทำงาน'],
    ['13-ffi-and-platforms', 'การต่อกับโค้ด native และแพลตฟอร์มเป้าหมาย'],
  ]],
  ['Library and tools', 'ไลบรารีและเครื่องมือ', [
    ['11-standard-library', 'ขอบเขตของไลบรารีมาตรฐาน'],
    ['12-toolchain-and-ecosystem', 'คำสั่ง แพ็กเกจ IDE และการ debug'],
    ['17-repository-and-tdd', 'โครงสร้าง repository และขั้นตอนพัฒนา'],
  ]],
  ['Quality', 'คุณภาพ', [
    ['14-security-and-reliability', 'ขอบเขตความปลอดภัยและ threat model'],
    ['15-testing-and-benchmarks', 'วิธีตรวจสอบและวัดผล'],
    ['21-competitive-assessment', 'แข่งกับภาษาที่มีอยู่ได้และไม่ได้อย่างไร'],
    ['22-v0.3-evaluation', 'รุ่น 0.3 พิสูจน์อะไรได้ เทียบกับเกณฑ์หยุดโครงการ'],
  ]],
  ['Project', 'โครงการ', [
    ['01-project-charter', 'วิสัยทัศน์ ขอบเขต และเกณฑ์ความสำเร็จ'],
    ['16-roadmap-and-team', 'แผนส่งมอบเป็นระยะ'],
    ['18-architecture-decisions', 'ทะเบียนการตัดสินใจเชิงสถาปัตยกรรม (ADR)'],
    ['19-open-questions', 'เรื่องที่ต้องตัดสินใจก่อนลงมือ'],
    ['24-production-plan', 'แผนแพ็กเกจที่ service จริงต้องใช้ M0 ถึง M12'],
  ]],
  ['Research', 'งานวิจัย', [
    ['27-cognitive-standard', 'ข้อเสนอ ยังไม่ได้สร้าง: มาตรฐานกลางของระบบรู้คิด (NCI) บน NEXUS'],
    ['28-teacher-system', 'ข้อเสนอ ยังไม่ได้สร้าง: ครูที่จูนตัวเรียนรู้ พร้อมข้อสอบและด่านกันลืม'],
  ]],
  ['After 1.0', 'หลังรุ่น 1.0', [
    ['08-distributed-systems', 'remote actor ความทนทาน และ protocol'],
    ['09-gpu-and-simd', 'GPU, SIMD และโมเดลการคำนวณ'],
    ['10-game-development', 'runtime สำหรับเกม ECS กราฟิก เสียง ฟิสิกส์'],
  ]],
];

// One line for each section of std/README.md, in Thai.
const STD_TH = {
  'encoding/hex': 'แปลง bytes เป็นเลขฐาน 16', 'encoding/base64': 'Base64 แบบมาตรฐานและแบบใช้ใน URL', 'encoding/json': 'อ่านและเขียน JSON', 'collections/map': 'hash map',
  'crypto/sha256': 'SHA-256, SHA-512, SHA-384, SHA-1', 'crypto/sha3': 'SHA-3 และ SHAKE', 'crypto/hmac': 'ลายเซ็นแบบใช้กุญแจร่วม และการเปรียบเทียบอย่างปลอดภัย', 'crypto/pbkdf2': 'สร้างกุญแจจากรหัสผ่าน สำหรับเก็บรหัสผ่าน',
  'crypto/mldsa': 'ML-DSA ลายเซ็นยุคหลังควอนตัม', 'crypto/rand': 'ตัวเลขและ bytes สุ่มสำหรับกุญแจ', 'crypto/tls': 'TLS 1.2 และ 1.3 ทั้งฝั่ง client และ server', 'crypto/pkey': 'กุญแจ ลายเซ็น และใบรับรอง (RSA, ECDSA, Ed25519, X.509)',
  io: 'Reader และ Writer', fs: 'ไฟล์และโฟลเดอร์', os: 'argument, environment, ไฟล์ .env และการจบโปรแกรม', time: 'นาฬิกา ระยะเวลา และวันที่', log: 'บันทึก log แบบข้อความหรือ JSON',
  sync: 'mutex, atomic และ channel', task: 'งานบน thread อื่น โดยมี group เป็นเจ้าของ', inspect: 'มองเข้าไปในโปรแกรมที่กำลังรัน ว่ามี task อะไรและแต่ละตัวรออะไร', trace: 'ตามรอย request เดียวผ่านทุก task และต่อไปยังโปรแกรมอื่น', 'trace/otlp': 'ส่งรอยนั้นไปยัง Jaeger, Tempo หรือ OpenTelemetry', service: 'จบโปรแกรมเมื่อระบบสั่ง และส่งต่อให้รุ่นใหม่โดยไม่มี request หลุด', 'database/sql': 'คำสั่ง พารามิเตอร์ แถวผลลัพธ์ และ transaction สำหรับฐานข้อมูล SQL', 'database/mysql': 'MySQL พร้อม TLS และ pool',
  'database/redis': 'Redis และ Valkey', aws: 'S3, SQS, SNS, SES, DynamoDB, Secrets Manager, Parameter Store, Lambda', net: 'TCP, UDP และการค้นหาชื่อโดเมน', 'net/http': 'HTTP/1.1 server, router และ client',
  'net/https': 'server และ client ของ HTTP ผ่าน TLS', 'net/http2': 'server ที่ตอบ HTTP/2 และ HTTP/1.1 บนพอร์ตเดียว ใช้ handler ชุดเดียวกัน และ client', 'net/https2': 'server และ client ของ net/http2 ผ่าน TLS', 'net/websocket': 'WebSocket ทั้งฝั่ง server และ client ตาม RFC 6455', 'compress/gzip': 'บีบอัดและคลายข้อมูลแบบ gzip', 'net/http/compress': 'บีบอัดคำตอบ HTTP ด้วย gzip', 'net/pubsub': 'ห้องสำหรับส่งข้อความถึงหลายคน พร้อมการตรวจสิทธิ์', 'net/http/middleware': 'request id, log, CORS, security header, token และ rate limit',
};

const PACKAGES = [
  ['jwt', 'JSON Web Tokens: HMAC, ML-DSA, RSA, ECDSA, Ed25519, and key sets.', 'JSON Web Token: HMAC, ML-DSA, RSA, ECDSA, Ed25519 และชุดกุญแจ (JWKS)'],
  ['postgres', 'PostgreSQL over TLS with a pool, written in NEXUS.', 'PostgreSQL ผ่าน TLS พร้อม pool เขียนด้วย NEXUS'],
  ['sqlite', 'SQLite as a driver of the SQL interface, with a pool.', 'SQLite ในฐานะ driver ของส่วนต่อประสาน SQL พร้อม pool'],
];

const walk = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? walk(join(dir, e.name)) : [join(dir, e.name)]));

export default (ctx) => {
  const { repo, nexus } = ctx;
  const read = (path) => readFileSync(join(repo, path), 'utf8');
  // `nexus doc file.nx` for one file; `nexus doc` in a directory for its package.
  const nexusDoc = (path, dir = '.') => execFileSync(nexus, path ? ['doc', path] : ['doc'], { cwd: join(repo, dir), encoding: 'utf8' });

  const docs = readdirSync(join(repo, 'docs')).filter((f) => f.endsWith('.md')).map((f) => f.slice(0, -3));
  const listed = GROUPS.flatMap(([, , list]) => list.map(([name]) => name));
  const missing = docs.filter((d) => !listed.includes(d));
  if (missing.length) throw new Error(`documents without a place in reference.mjs: ${missing.join(', ')}`);
  // A source as a page of `lang` shows it: the English, or its Thai from
  // th/ with the same ids on the headings.
  const render = (lang, key, english, options) => {
    const html = markdown(english, { ...options, lang });
    if (lang === 'en' || !english.trim()) return html;
    const ids = [...html.matchAll(/<h[1-6] id="([^"]+)"/g)].map((m) => m[1]);
    return markdown(thai(key, english), { ...options, lang, ids });
  };
  const titleOf = (name, lang) => {
    const english = read(`docs/${name}.md`);
    return (lang === 'th' ? thai(`docs/${name}.md`, english) : english).match(/^# (.+)$/m)[1].replace(/^\d+ — /, '');
  };

  // The sections of the guide, each a page, with the files whose API it shows.
  const guide = read('std/README.md');
  const chunks = guide.split(/^## /m).slice(1);
  const other = chunks.filter((chunk) => !chunk.startsWith('`'));
  const sections = chunks.filter((chunk) => chunk.startsWith('`')).map((chunk) => {
    const [heading, ...rest] = chunk.split('\n');
    const names = [...heading.matchAll(/`([^`]+)`/g)].map((m) => m[1]);
    const first = names[0].replace(/^std\//, '');
    const dir = first.includes('/') ? first.slice(0, first.lastIndexOf('/') + 1) : '';
    const modules = names.map((n, i) => (i === 0 ? first : n.startsWith('std/') ? n.slice(4) : dir + n));
    if (first === 'aws') modules.push(...readdirSync(join(repo, 'std/aws')).filter((f) => f.endsWith('.nx') && !f.endsWith('_test.nx')).map((f) => `aws/${f.slice(0, -3)}`));
    return { heading, first, modules, text: rest.join('\n'), anchor: `#${slug(heading)}` };
  });
  const covered = new Set(sections.flatMap((s) => s.modules));
  const sources = walk(join(repo, 'std')).filter((f) => f.endsWith('.nx') && !f.endsWith('_test.nx')).map((f) => relative(join(repo, 'std'), f).slice(0, -3)).filter((m) => m !== 'lib');
  const uncovered = sources.filter((m) => !covered.has(m));
  if (uncovered.length) throw new Error(`modules of std/ without a section in std/README.md: ${uncovered.join(', ')}`);

  const links = { 'std/README.md': 'std/', std: 'std/', docs: 'docs/', 'README.md': '' };
  for (const name of docs) links[`docs/${name}.md`] = `docs/${name}/`;
  for (const [name] of PACKAGES) links[`packages/${name}`] = links[`packages/${name}/README.md`] = `packages/${name}/`;
  const anchors = Object.fromEntries(sections.map((s) => [s.anchor, `std/${s.first}/`]));

  // Functions and types of a `nexus doc` output, for the search box.
  const names = (doc, module, path) => [...doc.matchAll(/^#### (\w+)$/gm)].map(([, name]) => ({ t: `${module}.${name}`, p: path, k: 'std', id: `${slug(module)}-${name.toLowerCase()}` }));
  ctx.symbols = [];
  const api = (doc, lang, key, from, module) => {
    // Drop the file's own title and opening comment: the guide above says it.
    const at = doc.search(/^### /m);
    return at < 0 ? '' : render(lang, key, doc.slice(at), { from, links, prefix: `${slug(module)}-` });
  };
  // The guide of `std` and its sections, in `lang`.
  const guideIn = (lang) => (lang === 'en' ? guide : thai('std/README.md', guide));
  // The heading ids of the English, to be those of the Thai.
  const idsOf = (english, options) => [...markdown(english, options).matchAll(/<h[1-6] id="([^"]+)"/g)].map((m) => m[1]);
  const renderPart = (lang, english, translated, options) => (lang === 'en' ? markdown(english, { ...options, lang }) : markdown(translated, { ...options, lang, ids: idsOf(english, { ...options, lang }) }));

  const pages = [];
  const sidebarDocs = (current) => (lang, t) => GROUPS.map(([en, th, list]) => `<p>${t(en, th)}</p><ul>${list.map(([name]) => `<li><a href="${href(lang, `docs/${name}/`)}"${name === current ? ' aria-current="page"' : ''}>${esc(titleOf(name, lang))}</a></li>`).join('')}</ul>`).join('');
  const sidebarStd = (current) => (lang) => `<p>std</p><ul class="mono">${sections.map((s) => `<li><a href="${href(lang, `std/${s.first}/`)}"${s.first === current ? ' aria-current="page"' : ''}>${s.first}</a></li>`).join('')}</ul>`;

  pages.push({
    path: 'docs/',
    section: 'docs/',
    toc: true,
    title: { en: 'Documentation', th: 'เอกสาร' },
    lead: { en: 'Guides for using NEXUS, and the design documents behind it.', th: 'คู่มือการใช้งาน NEXUS และเอกสารออกแบบที่อยู่เบื้องหลัง' },
    body: (t, lang) => {
      const guides = [
        ['install/', 'Install', 'ติดตั้ง', 'Build the compiler and run a first program.', 'build compiler และรันโปรแกรมแรก'],
        ['learn/', 'Tour of the language', 'ทัวร์ภาษา', 'The language in twenty minutes.', 'รู้จักภาษาใน 20 นาที'],
        ['how-it-works/', 'How it works', 'ระบบทำงานอย่างไร', 'Compiler, memory, concurrency, packages.', 'compiler หน่วยความจำ การทำงานพร้อมกัน และแพ็กเกจ'],
        ['docs/cli/', 'Command reference', 'คำสั่งของ nexus', 'Every command and variable.', 'คำสั่งและตัวแปรทั้งหมด'],
        ['std/', 'Standard library', 'ไลบรารีมาตรฐาน', 'Guides and API of every module.', 'คู่มือและ API ของทุกโมดูล'],
      ];
      return `<h2 id="guides">${t('Guides', 'คู่มือ')}</h2><ul class="index">${guides.map(([p, en, th, den, dth]) => `<li><a href="${href(lang, p)}">${t(en, th)}</a><span>${t(den, dth)}</span></li>`).join('')}</ul>
<h2 id="design">${t('Design documents', 'เอกสารออกแบบ')}</h2>
${note(t('Much of this set is a proposal. Where it differs from what is built, the code and the v0.1 scope document say what is true today.', 'เอกสารชุดนี้หลายส่วนเป็นข้อเสนอ ถ้าต่างจากสิ่งที่สร้างจริง ให้ยึดโค้ดและเอกสารขอบเขต v0.1 หน้าภาษาไทยแปลจากต้นฉบับภาษาอังกฤษ ถ้าความหมายต่างกันให้ยึดต้นฉบับ'))}
${GROUPS.map(([en, th, list]) => `<h3>${t(en, th)}</h3><ul class="index">${list.map(([name, line]) => `<li><a href="${href(lang, `docs/${name}/`)}">${esc(titleOf(name, lang))}</a>${lang === 'th' ? `<span>${line}</span>` : ''}</li>`).join('')}</ul>`).join('')}`;
    },
  });

  for (const [, , list] of GROUPS) {
    for (const [name, line] of list) {
      const title = titleOf(name, 'en');
      const titleTh = titleOf(name, 'th');
      pages.push({
        path: `docs/${name}/`,
        section: 'docs/',
        crumbs: [['docs/', 'Docs', 'เอกสาร']],
        title: { en: title, th: titleTh },
        description: { en: title, th: line },
        lead: { en: '', th: line },
        sidebar: sidebarDocs(name),
        body: (t, lang) => {
          const english = read(`docs/${name}.md`);
          const said = lang === 'th' ? note('หน้านี้แปลจากต้นฉบับภาษาอังกฤษใน repository ถ้าความหมายต่างกันให้ยึดต้นฉบับ') : '';
          const options = { from: `docs/${name}.md`, links };
          const html = renderPart(lang, english.replace(/^# .+\n/, ''), lang === 'th' ? thai(`docs/${name}.md`, english).replace(/^\s*# .+\n/, '') : '', options);
          return `${said}<div lang="${lang}">${html}</div><p class="source"><a href="${REPO}/blob/master/docs/${name}.md">${t('Source of this page', 'ต้นฉบับของหน้านี้')}</a></p>`;
        },
      });
    }
  }

  const stdIndex = guide.split(/^## /m)[0];
  pages.push({
    path: 'std/',
    section: 'std/',
    title: { en: 'Standard library', th: 'ไลบรารีมาตรฐาน' },
    lead: { en: '<code>std</code> comes with the compiler. A program imports a module by its path and needs no <code>require</code>.', th: '<code>std</code> มาพร้อม compiler โปรแกรม import ด้วย path ได้เลยโดยไม่ต้อง <code>require</code>' },
    body: (t, lang) => `
<nav class="subnav"><a href="${href(lang, 'std/')}" aria-current="page">${t('Standard library', 'ไลบรารีมาตรฐาน')}</a><a href="${href(lang, 'packages/')}">${t('Packages', 'แพ็กเกจ')}</a></nav>
<input class="filter" type="search" placeholder="${t('Filter modules', 'กรองรายชื่อโมดูล')}" aria-label="${t('Filter modules', 'กรองรายชื่อโมดูล')}">
<ul class="index modules">${sections.map((s) => {
      const en = stdIndex.split('\n').find((l) => l.startsWith('|') && l.includes(`\`std/${s.first}\``))?.split('|')[2].trim() ?? '';
      if (!STD_TH[s.first]) throw new Error(`no Thai line for std/${s.first}`);
      return `<li><a href="${href(lang, `std/${s.first}/`)}"><code>std/${s.first}</code></a><span>${lang === 'th' ? STD_TH[s.first] : esc(en).replace(/`([^`]+)`/g, '<code>$1</code>')}</span></li>`;
    }).join('')}</ul>
<div lang="${lang}">${renderPart(lang, other.map((chunk) => `## ${chunk}`).join(''), guideIn(lang).split(/^## /m).slice(1).filter((chunk) => !chunk.startsWith('`')).map((chunk) => `## ${chunk}`).join(''), { from: 'std/README.md', links, anchors })}</div>`,
  });

  for (const [at, s] of sections.entries()) {
    const docsOf = s.modules.map((m) => [m, nexusDoc(`std/${m}.nx`)]);
    for (const [m, doc] of docsOf) ctx.symbols.push(...names(doc, m.split('/').pop(), `std/${s.first}/`));
    pages.push({
      path: `std/${s.first}/`,
      section: 'std/',
      crumbs: [['std/', 'Standard library', 'ไลบรารีมาตรฐาน']],
      title: { en: `std/${s.first}`, th: `std/${s.first}` },
      description: { en: `std/${s.first} of the NEXUS standard library`, th: STD_TH[s.first] },
      lead: { en: '', th: STD_TH[s.first] },
      sidebar: sidebarStd(s.first),
      body: (t, lang) => `
<div lang="${lang}">${renderPart(lang, s.text, guideIn(lang).split(/^## /m).slice(1).filter((chunk) => chunk.startsWith('`'))[at].split('\n').slice(1).join('\n'), { from: 'std/README.md', links, anchors })}</div>
<h2 id="api">API</h2>
${docsOf.map(([m, doc]) => `<h3 class="module"><code>import "std/${m}"</code></h3><div lang="${lang}" class="api">${api(doc, lang, `api/std/${m}.md`, `std/${m}.nx`, m.split('/').pop()) || `<p>${t('No public declarations.', 'ไม่มีการประกาศสาธารณะ')}</p>`}</div>`).join('')}
<p class="source"><a href="${REPO}/blob/master/std/${s.first}.nx">${t('Source', 'ซอร์สโค้ด')}</a></p>`,
    });
  }

  pages.push({
    path: 'packages/',
    section: 'std/',
    title: { en: 'Packages', th: 'แพ็กเกจ' },
    lead: { en: 'Packages that live in the repository until they have their own.', th: 'แพ็กเกจที่อยู่ใน repository หลักไปก่อน จนกว่าจะแยกเป็นของตัวเอง' },
    body: (t, lang) => `
<nav class="subnav"><a href="${href(lang, 'std/')}">${t('Standard library', 'ไลบรารีมาตรฐาน')}</a><a href="${href(lang, 'packages/')}" aria-current="page">${t('Packages', 'แพ็กเกจ')}</a></nav>
${table([t('Package', 'แพ็กเกจ'), t('What it is', 'คืออะไร')], PACKAGES.map(([name, en, th]) => [`<a href="${href(lang, `packages/${name}/`)}"><code>packages/${name}</code></a>`, t(en, th)]))}
<p>${t('There is no public package site yet. <code>nexus get</code> fetches from git hosts, and you can run your own site and proxy with <code>nexus serve</code>.', 'ยังไม่มีเว็บรวมแพ็กเกจสาธารณะ <code>nexus get</code> ดึงจาก git host โดยตรง และคุณเปิดเว็บกับ proxy เองได้ด้วย <code>nexus serve</code>')} <a href="${href(lang, 'how-it-works/packages/')}">${t('How packages work', 'ระบบแพ็กเกจทำงานอย่างไร')}</a></p>`,
  });

  for (const [name, en, th] of PACKAGES) {
    const doc = nexusDoc(null, `packages/${name}`);
    ctx.symbols.push(...names(doc, name, `packages/${name}/`));
    pages.push({
      path: `packages/${name}/`,
      section: 'std/',
      crumbs: [['packages/', 'Packages', 'แพ็กเกจ']],
      title: { en: `packages/${name}`, th: `packages/${name}` },
      description: { en, th },
      lead: { en, th },
      toc: true,
      body: (t, lang) => `
<div lang="${lang}">${renderPart(lang, read(`packages/${name}/README.md`).replace(/^# .+\n/, ''), lang === 'th' ? thai(`packages/${name}/README.md`, read(`packages/${name}/README.md`)).replace(/^\s*# .+\n/, '') : '', { from: `packages/${name}/README.md`, links, anchors })}</div>
<h2 id="api">API</h2>
<div lang="${lang}" class="api">${api(doc, lang, `api/packages/${name}.md`, `packages/${name}/lib.nx`, name)}</div>
<p class="source"><a href="${REPO}/tree/master/packages/${name}">${t('Source', 'ซอร์สโค้ด')}</a></p>`,
    });
  }
  return pages;
};
