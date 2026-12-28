// Every number on this page is read from the tables of README.md.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { esc, table, block, href, REPO } from '../ui.mjs';

export function readmeTables(repo) {
  const tables = [];
  let current = null;
  for (const line of readFileSync(join(repo, 'README.md'), 'utf8').split('\n')) {
    if (!line.startsWith('|')) { current = null; continue; }
    const cells = line.slice(1, -1).split('|').map((c) => c.trim());
    if (!current) tables.push((current = { head: cells, rows: [] }));
    else if (!cells.every((c) => /^:?-+:?$/.test(c))) current.rows.push(cells);
  }
  return tables;
}

// The one table of README.md with these first headers; `columns` tells
// apart two that start alike.
const find = (tables, first, columns) => {
  const found = tables.filter((t) => first.every((h, i) => t.head[i] === h) && (!columns || t.head.length === columns));
  if (found.length !== 1) throw new Error(`README.md has ${found.length} tables that start with: ${first.join(' | ')}`);
  return found[0];
};

export function timeChart(ctx, t) {
  const { rows } = find(readmeTables(ctx.repo), ['Benchmark', 'NEXUS', 'Rust', 'Go', 'NEXUS against Rust']);
  const panels = rows.map((row) => {
    const name = row[0].match(/`(\w+)`/)[1];
    const values = [['NEXUS', row[1]], ['Rust', row[2]], ['Go', row[3]]].map(([who, text]) => [who, parseInt(text, 10), text]);
    const max = Math.max(...values.map((v) => v[1]));
    return `<div class="panel"><h3>${name}</h3>${values.map(([who, ms, text]) => `<div class="bar${who === 'NEXUS' ? ' own' : ''}" title="${name}, ${who}: ${text}"><span>${who}</span><svg width="100%" height="10" aria-hidden="true"><rect width="${((ms / max) * 100).toFixed(1)}%" height="10" rx="3"/></svg><b>${text}</b></div>`).join('')}</div>`;
  });
  return `<figure class="chart"><figcaption>${t('Milliseconds for the whole program. Each panel has its own scale.', 'เวลารวมของทั้งโปรแกรม (มิลลิวินาที) แต่ละกรอบใช้สเกลของตัวเอง')}</figcaption><div class="panels">${panels.join('')}</div></figure>`;
}

const TH = {
  Benchmark: 'โปรแกรมทดสอบ', Server: 'Server', 'Connections kept open': 'เปิดการเชื่อมต่อค้างไว้', 'A new connection for each request': 'เชื่อมต่อใหม่ทุก request',
  'Against Rust': 'เทียบ Rust', 'Against Go': 'เทียบ Go', 'Memory after': 'หน่วยความจำหลังทดสอบ', Executable: 'ขนาดไฟล์', Memory: 'หน่วยความจำ', Threads: 'Thread',
  'Requests beside them': 'request ที่ตอบได้ระหว่างนั้น', Service: 'Service', 'A row read': 'อ่านหนึ่งแถว', 'A row added': 'เพิ่มหนึ่งแถว', Units: 'จำนวนหน่วย',
  'Lines of NEXUS': 'บรรทัด NEXUS', 'NEXUS, check only': 'NEXUS ตรวจอย่างเดียว', 'NEXUS, whole build': 'NEXUS build เต็ม', 'Rust, no optimization': 'Rust แบบไม่ optimize',
  'Rust, optimized': 'Rust แบบ optimize', 'NEXUS against Rust': 'NEXUS เทียบ Rust', 'NEXUS against Go': 'NEXUS เทียบ Go', 'NEXUS before': 'NEXUS ก่อนปรับ',
};

// Words in the cells of those tables. A cell that is not here stays as
// README.md has it. The name before `: ` of a benchmark is kept.
const CELLS = {
  'build a text of 2,000,000 numbers, read it 5 times': 'สร้างข้อความจากตัวเลข 2,000,000 ตัว แล้วอ่าน 5 รอบ',
  'quicksort of 2,000,000 numbers': 'quicksort ตัวเลข 2,000,000 ตัว',
  '500,000 inserts, 1,000,000 lookups, every second key removed': 'ใส่ 500,000 ครั้ง ค้นหา 1,000,000 ครั้ง และลบ key ตัวเว้นตัว',
  '4,000,000 short strings made and released': 'สร้างและคืน string สั้น 4,000,000 ตัว',
  '20,000,000 steps along links between 1,000,000 nodes': 'เดินตามลิงก์ 20,000,000 ก้าว ระหว่าง 1,000,000 โหนด',
  '200,000 values in an arena, 5,000,000 times one removed and one added': 'ค่า 200,000 ตัวใน arena ลบหนึ่งและเพิ่มหนึ่ง 5,000,000 ครั้ง',
  'Rust, a thread for every connection': 'Rust แบบ thread ต่อหนึ่งการเชื่อมต่อ',
};

const thCell = (cell) => {
  const [, name = '', text] = cell.match(/^(`\w+`: )?(.*)$/);
  return name + (CELLS[text] ?? text);
};

const inline = (cell) => esc(cell).replace(/`([^`]+)`/g, '<code>$1</code>').replace(/\*\*([^*]+)\*\*/g, '<b>$1</b>');

export default (ctx) => [{
  path: 'benchmarks/',
  section: 'benchmarks/',
  toc: true,
  title: { en: 'Benchmarks', th: 'ผลวัดประสิทธิภาพ' },
  lead: { en: 'Measurements of small programs on a few machines. They show where the bootstrap compiler stands, not how a large system behaves.', th: 'เป็นการวัดจากโปรแกรมเล็กบนเครื่องไม่กี่แบบ บอกได้ว่า compiler รุ่นตั้งต้นอยู่ตรงไหน แต่ยังไม่บอกว่าระบบขนาดใหญ่จะเป็นอย่างไร' },
  body: (t, lang) => {
    const tables = readmeTables(ctx.repo);
    const show = (first, columns) => {
      const found = find(tables, first, columns);
      return table(found.head.map((h) => inline(lang === 'th' ? TH[h] ?? h : h)), found.rows.map((r) => r.map((c) => inline(lang === 'th' ? thCell(c) : c))));
    };
    return `
<h2 id="time">${t('Run time', 'เวลาทำงาน')}</h2>
<p>${t('Apple M4 Max, macOS, 2026-12-26. NEXUS with <code>clang -O2</code>, rustc with <code>opt-level=3</code>, Go 1.27. Median of 10 runs after one warm-up. Lower is better.', 'Apple M4 Max, macOS, 26 ธ.ค. 2026 NEXUS ใช้ <code>clang -O2</code>, rustc ใช้ <code>opt-level=3</code>, Go 1.27 ค่ามัธยฐานจาก 10 รอบหลังอุ่นเครื่องหนึ่งรอบ ค่าน้อยกว่าดีกว่า')}</p>
${timeChart(ctx, t)}
${show(['Benchmark', 'NEXUS', 'Rust', 'Go', 'NEXUS against Rust'])}
<p>${t('<code>graph</code> and <code>churn</code> test handles. On Linux x86-64, on shared CI machines, <code>graph</code> depends on the processor: 1.08 to 1.24 times Rust on the four kinds measured.', '<code>graph</code> และ <code>churn</code> ใช้ทดสอบ handle บน Linux x86-64 ของ CI ผลของ <code>graph</code> ขึ้นกับ CPU คือ 1.08 ถึง 1.24 เท่าของ Rust จาก CPU สี่แบบที่วัด')}</p>
<h2 id="memory">${t('Peak memory', 'หน่วยความจำสูงสุด')}</h2>
${show(['Benchmark', 'NEXUS', 'Rust', 'Go'], 4)}
<h2 id="server">${t('An HTTP server', 'HTTP server')}</h2>
<p>${t('Requests answered in a second with 16 connections, median of 5 rounds, measured 2026-12-27. Higher is better. The load is made on the same machine.', 'จำนวน request ต่อวินาทีด้วย 16 การเชื่อมต่อ ค่ามัธยฐานจาก 5 รอบ วัดเมื่อ 27 ธ.ค. 2026 ค่ามากกว่าดีกว่า โดยตัวยิงโหลดอยู่เครื่องเดียวกัน')}</p>
${show(['Server', 'Connections kept open'])}
<h3>${t('With 10,000 idle connections', 'ขณะมีการเชื่อมต่อว่าง 10,000 เส้น')}</h3>
${show(['Server', 'Memory'])}
<h2 id="service">${t('A service with tokens and a database', 'service ที่มี token และฐานข้อมูล')}</h2>
${show(['Service', 'Connections kept open'])}
${show(['Service', 'A row read'])}
<h2 id="compile">${t('Time to compile', 'เวลา compile')}</h2>
${show(['Units'])}
<h2 id="repeat">${t('Measure it yourself', 'ลองวัดเอง')}</h2>
${block(`python3 benchmarks/run.py       # ${t('the six programs', 'โปรแกรม 6 ตัว')}
python3 benchmarks/http.py      # HTTP server
python3 benchmarks/idle.py      # ${t('idle connections', 'การเชื่อมต่อว่าง')}
python3 benchmarks/service.py   # service
python3 benchmarks/compile.py   # ${t('time to compile', 'เวลา compile')}`, 'text')}
<p><a href="${REPO}/tree/master/benchmarks">${t('Programs and raw results', 'โค้ดและผลดิบ')}</a> · <a href="${href(lang, 'why/')}#kill">${t('What these numbers decide', 'ตัวเลขเหล่านี้ใช้ตัดสินอะไร')}</a></p>
`;
  },
}];
