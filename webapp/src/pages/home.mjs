import { example, block, table, href } from '../ui.mjs';
import { timeChart } from './benchmarks.mjs';

const SAMPLES = [
  ['ownership', 'Ownership', 'ความเป็นเจ้าของ'],
  ['hello', 'Hello', 'สวัสดี'],
  ['errors', 'Errors', 'ข้อผิดพลาด'],
  ['arena', 'Arenas', 'Arena'],
  ['tasks', 'Tasks', 'งานหลาย thread'],
  ['moved', 'A refused program', 'โค้ดที่ไม่ผ่าน'],
];

const STAGES = [
  ['Source', 'ซอร์สโค้ด', '.nx'],
  ['Parse', 'อ่านไวยากรณ์', 'lexer, parser'],
  ['Check', 'ตรวจชนิด', 'check.rs'],
  ['NEXUS IR', 'NEXUS IR', 'lower.rs, verify.rs'],
  ['Ownership', 'ตรวจความเป็นเจ้าของ', 'own.rs, borrow.rs'],
  ['LLVM IR', 'LLVM IR', 'llvm.rs'],
  ['Native', 'โปรแกรม native', 'clang -O2'],
];

export const pipeline = (t) => `<ol class="pipeline">${STAGES.map(([en, th, file], i) => `<li${i >= 1 && i <= 5 ? ' class="own"' : ''}><b>${t(en, th)}</b><small>${file}</small></li>`).join('')}</ol>`;

export default (ctx) => [{
  path: '',
  section: '',
  wide: true,
  description: { en: 'NEXUS: the simplicity of Go, the safety of Rust, and a runtime that aims for Erlang/Elixir. An experimental compiled language for backend services.', th: 'NEXUS: เรียบง่ายอย่าง Go ปลอดภัยอย่าง Rust และมุ่งสู่ runtime อย่าง Erlang/Elixir ภาษาเชิงทดลองสำหรับงาน backend' },
  title: { en: 'NEXUS: memory safety without lifetimes and without a garbage collector', th: 'NEXUS: ปลอดภัยด้านหน่วยความจำ ไม่ต้องเขียน lifetime ไม่ใช้ garbage collector' },
  body: (t, lang) => `
<section class="hero">
<div class="wrap">
<div class="hero-text">
<p class="eyebrow">${t('Experimental language, v0.3', 'ภาษาเชิงทดลอง รุ่น 0.3')}</p>
<h1>${t('Memory safety without lifetime annotations and without a garbage collector.', 'ปลอดภัยด้าน<span class="nb">หน่วยความจำ</span> โดยไม่ต้องเขียน lifetime และไม่ใช้ garbage collector')}</h1>
<p class="lead">${t('NEXUS compiles to native code. A value has one owner and is freed where that owner ends. The compiler checks every borrow, and you write no lifetimes.', 'NEXUS compile เป็นโปรแกรม native ค่าทุกค่ามีเจ้าของคนเดียว และถูกคืนหน่วยความจำเมื่อเจ้าของจบ compiler ตรวจการยืมทุกครั้งโดยที่คุณไม่ต้องเขียน lifetime เลย')}</p>
<p class="actions"><a class="button primary" href="${href(lang, 'install/')}">${t('Install', 'ติดตั้ง')}</a><a class="button" href="${href(lang, 'learn/')}">${t('Take the tour', 'เริ่มทัวร์ภาษา')}</a></p>
<p class="platforms">macOS Apple Silicon · Linux x86-64 · ${t('built from source', 'build จากซอร์ส')}</p>
</div>
<div class="hero-code tabs">
<div role="tablist" aria-label="${t('Examples', 'ตัวอย่าง')}">${SAMPLES.map(([id, en, th], i) => `<button role="tab" type="button" id="tab-${id}" aria-controls="panel-${id}" aria-selected="${i === 0}">${t(en, th)}</button>`).join('')}</div>
${SAMPLES.map(([id], i) => `<div role="tabpanel" id="panel-${id}" aria-labelledby="tab-${id}"${i ? ' hidden' : ''}>${example(ctx.web, t, id)}</div>`).join('')}
</div>
</div>
</section>

<section class="band" id="goals">
<div class="wrap">
<h2>${t('The simplicity of Go, the safety of Rust, and a runtime that aims for Erlang/Elixir', '<span class="nb">เรียบง่ายอย่าง Go</span> <span class="nb">ปลอดภัยอย่าง Rust</span> และ<span class="nb">มุ่งสู่ runtime อย่าง Erlang/Elixir</span>')}</h2>
<p class="intro">${t('For backend developers who want all three in one language, with the core modules shipped with the compiler. These are the goals of the project. The table says how far each one has come.', 'สำหรับนักพัฒนา backend ที่ต้องการทั้งสามอย่างในภาษาเดียว พร้อมโมดูลหลักที่มากับ compiler ทั้งหมดนี้คือ<span class="nb">เป้าหมาย</span>ของโครงการ ตารางด้านล่างบอกว่าแต่ละข้อไปถึงไหนแล้ว')}</p>
${table([t('Goal', 'เป้าหมาย'), t('There today', 'มีแล้ววันนี้'), t('Not there yet', 'ยังไม่มี')], [
  [`<b>${t('Simple to write, like Go', 'เขียนง่ายแบบ Go')}</b>`, t('No lifetimes to write. Tasks, groups, and channels. One <code>nexus</code> command to build, test, and fetch packages.', 'ไม่ต้องเขียน lifetime มี task, group และ channel ใช้คำสั่ง <code>nexus</code> ตัวเดียวทั้ง build ทดสอบ และดึงแพ็กเกจ'), t('The syntax is closer to Rust than to Go. No Go developer has tried the tutorial.', 'ไวยากรณ์ใกล้ Rust มากกว่า Go และยังไม่มีนักพัฒนา Go ทดลองบทเรียน')],
  [`<b>${t('Safe, like Rust', 'ปลอดภัยแบบ Rust')}</b>`, t('The compiler checks ownership and borrows and refuses data races. No garbage collector.', 'compiler ตรวจความเป็นเจ้าของและการยืม ไม่ยอมให้เกิด data race และไม่ใช้ garbage collector'), t('No review from outside the project.', 'ยังไม่มีคนนอกโครงการตรวจทาน')],
  [`<b>${t('A runtime like Erlang/Elixir', 'Runtime แบบ Erlang/Elixir')}</b>`, t('Quiet connections wait without a thread. A group owns its tasks and can ask them to stop. A task that fails ends alone, the server answers 500 for a failed handler, and <code>task.supervise</code> runs a failed task again. Any task can send to a connection that waits, also to a whole room. A running program can be looked into, a request followed through its tasks, and a new version of a server put into place without a dropped request.', 'การเชื่อมต่อที่เงียบรอได้โดยไม่ถือ thread group เป็นเจ้าของ task และสั่งให้หยุดได้ task ที่พังจบเฉพาะตัวมัน server ตอบ 500 เมื่อ handler พัง และ <code>task.supervise</code> รัน task ที่พังใหม่ task ใดก็ส่งข้อความไปยังการเชื่อมต่อที่รออยู่ได้ รวมถึงส่งทั้งห้อง มองเข้าไปในโปรแกรมที่กำลังรันได้ ตามรอย request ผ่านทุก task ของมันได้ และเปลี่ยนรุ่นของ server ได้โดยไม่มี request หลุด'), t('Several machines.', 'การทำงานหลายเครื่อง')],
  [`<b>${t('Core modules included', 'โมดูลหลักมาพร้อม')}</b>`, t('HTTP/1.1, HTTP/2, gzip, server-sent events, WebSocket, publish and subscribe, TLS, JSON, cryptography, SQL, MySQL, Redis, AWS, and logging in <code>std</code>. PostgreSQL, SQLite, and JWT as packages.', 'HTTP/1.1, HTTP/2, gzip, server-sent events, WebSocket, publish/subscribe, TLS, JSON, การเข้ารหัส, SQL, MySQL, Redis, AWS และ log อยู่ใน <code>std</code> ส่วน PostgreSQL, SQLite และ JWT เป็นแพ็กเกจ'), t('Protobuf for gRPC, and HTTP/3.', 'protobuf สำหรับ gRPC และ HTTP/3')],
])}
<p><a href="${href(lang, 'status/')}">${t('Status and roadmap', 'สถานะและแผนงาน')}</a></p>
</div>
</section>

<section class="band tint">
<div class="wrap">
<h2>${t('How it stays safe', 'ปลอดภัยได้อย่างไร')}</h2>
<div class="rows">
<article><span>01</span><h3>${t('One owner', 'เจ้าของคนเดียว')}</h3><p>${t('A value that owns memory has exactly one owner. Assigning, passing, and returning move it. It is freed where its owner ends, so you free nothing and no collector runs.', 'ค่าที่ถือหน่วยความจำมีเจ้าของได้คนเดียว การกำหนดค่า ส่งเข้าฟังก์ชัน หรือ return คือการย้ายเจ้าของ เมื่อเจ้าของจบ หน่วยความจำถูกคืนทันที คุณไม่ต้อง free เอง และไม่มี collector ทำงานเบื้องหลัง')}</p><a href="${href(lang, 'how-it-works/memory/')}#ownership">${t('Ownership', 'ความเป็นเจ้าของ')}</a></article>
<article><span>02</span><h3>${t('Borrows that are not stored', 'การยืมที่เก็บไว้ไม่ได้')}</h3><p>${t('A borrow can be an argument, a local, or a result. It cannot be a field or a list element. Because of that one restriction the compiler needs no lifetime annotations.', 'การยืมใช้เป็น argument ตัวแปรในฟังก์ชัน หรือค่าที่ return ได้ แต่เก็บเป็น field หรือใส่ใน list ไม่ได้ ข้อจำกัดข้อเดียวนี้ทำให้ไม่ต้องเขียน lifetime')}</p><a href="${href(lang, 'how-it-works/memory/')}#borrows">${t('Borrows', 'การยืม')}</a></article>
<article><span>03</span><h3>${t('Arenas and checked handles', 'Arena และ handle ที่ถูกตรวจ')}</h3><p>${t('Values that point at each other live in an arena and are named by handles. A handle whose value was removed is caught when it is used, and the program stops instead of reading other memory.', 'ค่าที่ต้องชี้หากันจะอยู่ใน arena และอ้างถึงด้วย handle ถ้าใช้ handle ของค่าที่ถูกลบแล้ว โปรแกรมจะหยุด แทนที่จะไปอ่านหน่วยความจำของค่าอื่น')}</p><a href="${href(lang, 'how-it-works/memory/')}#arenas">Arena</a></article>
</div>
</div>
</section>

<section class="band">
<div class="wrap">
<h2>${t('From source to a native program', 'จากซอร์สโค้ดสู่โปรแกรม native')}</h2>
<p class="intro">${t('The compiler owns every step down to its own IR, where ownership is checked and the places where values are freed are decided. LLVM, through clang, only turns the result into machine code.', 'compiler ของ NEXUS ดูแลทุกขั้นจนถึง IR ของตัวเอง ซึ่งเป็นจุดที่ตรวจความเป็นเจ้าของและกำหนดว่าจะคืนหน่วยความจำตรงไหน ส่วน LLVM ผ่าน clang ทำหน้าที่แปลงผลลัพธ์เป็นรหัสเครื่องเท่านั้น')}</p>
${pipeline(t)}
<p><a href="${href(lang, 'how-it-works/')}">${t('Read how the system works', 'อ่านว่าระบบทำงานอย่างไร')}</a></p>
</div>
</section>

<section class="band tint">
<div class="wrap split">
<div>
<h2>${t('Run time, beside Rust and Go', 'เวลาทำงาน เทียบกับ Rust และ Go')}</h2>
<p>${t('Six small programs, the same algorithm in each language, median of 10 runs on an Apple M4 Max on 2026-12-26. Lower is better. They do not show how a large program behaves.', 'โปรแกรมเล็ก 6 ตัว ใช้อัลกอริทึมเดียวกันทุกภาษา ค่ามัธยฐานจาก 10 รอบบน Apple M4 Max เมื่อ 26 ธ.ค. 2026 ค่าน้อยกว่าดีกว่า ผลนี้ยังไม่บอกว่าโปรแกรมขนาดใหญ่จะเป็นอย่างไร')}</p>
<p><a href="${href(lang, 'benchmarks/')}">${t('All results and how they were measured', 'ผลทั้งหมดและวิธีวัด')}</a></p>
</div>
${timeChart(ctx, t)}
</div>
</section>

<section class="band">
<div class="wrap split">
<div>
<h2>${t('Written for backend services', 'ออกแบบมาเพื่องาน backend')}</h2>
<p>${t('The standard library has an HTTP/1.1 server and client, gzip, a WebSocket server and client with publish and subscribe, TLS, JSON, hashes and signatures, MySQL, Redis, and AWS. PostgreSQL, SQLite, and JWT are packages in the repository.', 'ไลบรารีมาตรฐานมี HTTP/1.1 ทั้ง server และ client, gzip, WebSocket ทั้ง server และ client พร้อม publish/subscribe, TLS, JSON, hash และลายเซ็นดิจิทัล, MySQL, Redis และ AWS ส่วน PostgreSQL, SQLite และ JWT เป็นแพ็กเกจใน repository')}</p>
<ul class="links"><li><a href="${href(lang, 'std/')}">${t('Standard library', 'ไลบรารีมาตรฐาน')}</a></li><li><a href="${href(lang, 'packages/')}">${t('Packages', 'แพ็กเกจ')}</a></li></ul>
</div>
<div>${example(ctx.web, t, 'server', { output: false })}${block('nexus run server.nx\ncurl "http://127.0.0.1:8080/hello?name=NEXUS"\n# Hello, NEXUS', 'text')}</div>
</div>
</section>

<section class="band tint">
<div class="wrap split">
<div>
<h2>${t('What is not there yet', 'สิ่งที่ยังไม่มี')}</h2>
<p>${t('NEXUS is an experiment and not ready for production. Read this list before you decide to use it.', 'NEXUS ยังเป็นงานทดลอง ยังไม่พร้อมใช้ใน production ควรอ่านรายการนี้ก่อนตัดสินใจใช้')}</p>
<p><a href="${href(lang, 'status/')}">${t('Status and roadmap', 'สถานะและแผนงาน')}</a></p>
</div>
<ul class="plain-list">
<li>${t('Nothing stops a handler that only computes; a time limit ends its waits.', 'หยุด handler ที่คำนวณอย่างเดียวไม่ได้ การจำกัดเวลาทำได้แค่ให้เลิกรอ')}</li>
<li>${t('A long task that never waits cannot be stopped from outside.', 'task ที่คำนวณนานโดยไม่รออะไรเลย สั่งหยุดจากภายนอกไม่ได้')}</li>
<li>${t('There is no HTTP/3, and a server does not get or renew its certificate by itself. A reverse proxy in front does both.', 'ยังไม่มี HTTP/3 และ server ยังขอหรือต่ออายุ certificate เองไม่ได้ ถ้าต้องการให้วาง reverse proxy ไว้ข้างหน้า')}</li>
<li>${t('No formatter, language server, debugger support, or Windows build.', 'ยังไม่มี formatter, language server, การรองรับ debugger และรุ่น Windows')}</li>
<li>${t('Nobody outside the project has reviewed the code.', 'ยังไม่มีคนนอกโครงการตรวจทานโค้ด')}</li>
<li>${t('No license file is in the repository yet.', 'repository ยังไม่มีไฟล์ license')}</li>
</ul>
</div>
</section>
`,
}];
