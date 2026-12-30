// "How it works": the system, explained from the source of the compiler and the documents.
import { example, block, table, note, href } from '../ui.mjs';
import { pipeline } from './home.mjs';

const PAGES = [
  ['how-it-works/', 'Overview and compiler', 'ภาพรวมและ compiler'],
  ['how-it-works/memory/', 'Memory safety', 'ความปลอดภัยของหน่วยความจำ'],
  ['how-it-works/concurrency/', 'Concurrency and servers', 'การทำงานพร้อมกันและ server'],
  ['how-it-works/packages/', 'Packages and tools', 'แพ็กเกจและเครื่องมือ'],
  ['how-it-works/quality/', 'Testing and safety limits', 'การทดสอบและขอบเขตความปลอดภัย'],
];

const sidebar = (current) => (lang, t) => `<p>${t('How it works', 'ระบบทำงานอย่างไร')}</p><ul>${PAGES.map(([path, en, th]) => `<li><a href="${href(lang, path)}"${path === current ? ' aria-current="page"' : ''}>${t(en, th)}</a></li>`).join('')}</ul>`;

const page = (path, title, lead, body) => ({ path, section: 'how-it-works/', title, lead, sidebar: sidebar(path), body });

export default (ctx) => [
  page('how-it-works/',
    { en: 'How NEXUS works', th: 'ระบบ NEXUS ทำงานอย่างไร' },
    { en: 'The whole system is one program, <code>nexus</code>, a standard library written in NEXUS, and <code>clang</code>.', th: 'ทั้งระบบประกอบด้วยโปรแกรม <code>nexus</code> ตัวเดียว ไลบรารีมาตรฐานที่เขียนด้วย NEXUS และ <code>clang</code>' },
    (t) => `
<h2 id="parts">${t('The parts', 'ส่วนประกอบ')}</h2>
${table([t('Part', 'ส่วน'), t('What it does', 'หน้าที่'), t('Where', 'อยู่ที่')], [
  [t('Compiler', 'Compiler'), t('Reads, checks, and translates a program. Written in Rust.', 'อ่าน ตรวจ และแปลโปรแกรม เขียนด้วย Rust'), '<code>compiler/</code>'],
  [t('C runtime', 'Runtime ภาษา C'), t('Strings, lists, arenas, and what happens when a check fails. Compiled with every program.', 'จัดการ string, list, arena และสิ่งที่เกิดขึ้นเมื่อตรวจไม่ผ่าน compile ไปกับทุกโปรแกรม'), '<code>compiler/src/runtime.c</code>'],
  [t('Standard library', 'ไลบรารีมาตรฐาน'), t('NEXUS, with small C files where it meets the system.', 'เขียนด้วย NEXUS และมีไฟล์ C ขนาดเล็กตรงจุดที่ต่อกับระบบ'), '<code>std/</code>'],
  [t('Packages', 'แพ็กเกจ'), t('JWT, PostgreSQL, SQLite.', 'JWT, PostgreSQL, SQLite'), '<code>packages/</code>'],
  ['clang / LLVM', t('Turns LLVM IR into machine code and links it.', 'แปลง LLVM IR เป็นรหัสเครื่องและ link'), t('From your system', 'ของระบบคุณ')],
])}

<h2 id="pipeline">${t('The compiler pipeline', 'ลำดับการ compile')}</h2>
${pipeline(t)}
<h3>${t('1. Loading and parsing', '1. โหลดและอ่านไวยากรณ์')}</h3>
<p>${t('The main file and everything it imports are read. <code>lexer.rs</code> makes tokens and <code>parser.rs</code> builds a syntax tree. Errors name the file, line, and column.', 'อ่านไฟล์หลักและทุกไฟล์ที่ import <code>lexer.rs</code> แยกคำ แล้ว <code>parser.rs</code> สร้าง syntax tree error ทุกอันระบุไฟล์ บรรทัด และคอลัมน์')}</p>
<h3>${t('2. Checking', '2. ตรวจความถูกต้อง')}</h3>
<p>${t('<code>check.rs</code> resolves names and checks types. It writes the type on every expression and settles what each call refers to. Generic functions are checked and then made concrete for each type they are used with.', '<code>check.rs</code> จับคู่ชื่อและตรวจชนิดข้อมูล กำกับชนิดให้ทุกนิพจน์ และสรุปว่าแต่ละการเรียกหมายถึงอะไร ฟังก์ชัน generic ถูกตรวจแล้วสร้างเป็นรุ่นเฉพาะตามชนิดที่ใช้จริง')}</p>
<h3>${t('3. NEXUS IR', '3. NEXUS IR')}</h3>
<p>${t('<code>lower.rs</code> turns the tree into NIR, a typed control-flow graph. Ownership becomes explicit here: an owning value is read with <code>move</code>, and every such local gets a <code>drop</code> at each exit of its scope.', '<code>lower.rs</code> แปลง tree เป็น NIR ซึ่งเป็นกราฟลำดับการทำงานที่มีชนิดข้อมูล ความเป็นเจ้าของถูกเขียนออกมาชัดเจนในขั้นนี้ ค่าที่มีเจ้าของถูกอ่านด้วย <code>move</code> และตัวแปรเหล่านั้นได้คำสั่ง <code>drop</code> ที่ทุกทางออกของ scope')}</p>
<h3>${t('4. Ownership and borrows', '4. ตรวจความเป็นเจ้าของและการยืม')}</h3>
<p>${t('<code>own.rs</code> computes, at every point, which values are still held. It rejects the use of a moved value and removes the drops of values that were moved away, so each value is freed exactly once with no flag at run time. <code>borrow.rs</code> shows that a borrow returned by a call stays good until its last use. <code>verify.rs</code> checks the IR before and after.', '<code>own.rs</code> คำนวณว่า ณ แต่ละจุดยังถือค่าอะไรอยู่ ปฏิเสธการใช้ค่าที่ย้ายไปแล้ว และตัด drop ของค่าที่ถูกย้ายออก ทำให้ทุกค่าถูกคืนครั้งเดียวพอดีโดยไม่ต้องมี flag ตอนรัน <code>borrow.rs</code> พิสูจน์ว่าการยืมที่ฟังก์ชันคืนมายังใช้ได้จนถึงการใช้ครั้งสุดท้าย ส่วน <code>verify.rs</code> ตรวจ IR ทั้งก่อนและหลัง')}</p>
<h3>${t('5. Code generation', '5. สร้างโค้ดเครื่อง')}</h3>
<p>${t('<code>llvm.rs</code> writes textual LLVM IR. <code>clang -O2</code> compiles it with the runtime and the C of the modules that are used. Each source file is compiled on its own and the result is cached, so a later build compiles only what changed.', '<code>llvm.rs</code> เขียน LLVM IR เป็นข้อความ แล้ว <code>clang -O2</code> compile รวมกับ runtime และไฟล์ C ของโมดูลที่ใช้ ซอร์สแต่ละไฟล์ compile แยกกันและเก็บผลไว้ การ build ครั้งถัดไปจึง compile เฉพาะส่วนที่เปลี่ยน')}</p>
${note(t('Look inside: <code>nexus emit-ir file.nx</code> prints the NEXUS IR and <code>nexus emit-llvm file.nx</code> the LLVM IR.', 'ลองดูข้างในได้: <code>nexus emit-ir file.nx</code> แสดง NEXUS IR และ <code>nexus emit-llvm file.nx</code> แสดง LLVM IR'))}

<h2 id="speed">${t('Time to compile', 'เวลาในการ compile')}</h2>
<p>${t('A generated program of 260,000 lines is checked in 0.5 s and built whole in 2.6 s: about 10 times faster than an optimized Rust build, and close to Go (2.3 s). <code>clang</code> compiles several files at once, and a very large file in parts. With <code>--quick</code>, which leaves the optimization out, it takes 1.2 s, and the program runs slower. Small programs still build faster in Go. Measured on an Apple M4 Max, 2026-12-29.', 'โปรแกรมที่สร้างขึ้น 260,000 บรรทัด ตรวจเสร็จใน 0.5 วินาที และ build ทั้งหมดใน 2.6 วินาที เร็วกว่า Rust แบบ optimize ราว 10 เท่า และใกล้เคียง Go (2.3 วินาที) เพราะ <code>clang</code> compile หลายไฟล์พร้อมกัน และแบ่งไฟล์ที่ใหญ่มากเป็นส่วน ถ้าใส่ <code>--quick</code> ซึ่งตัดการ optimize ออก จะใช้ 1.2 วินาที แต่โปรแกรมทำงานช้าลง โปรแกรมขนาดเล็ก Go ยัง build เร็วกว่า วัดบน Apple M4 Max เมื่อ 29 ธ.ค. 2026')}</p>
`),

  page('how-it-works/memory/',
    { en: 'Memory safety', th: 'ความปลอดภัยของหน่วยความจำ' },
    { en: 'Four tools cover what other languages do with a garbage collector or lifetime annotations.', th: 'เครื่องมือสี่อย่างทำหน้าที่แทนสิ่งที่ภาษาอื่นใช้ garbage collector หรือ lifetime' },
    (t) => `
<h2 id="choose">${t('Which one to use', 'เลือกใช้อย่างไร')}</h2>
${table([t('You need', 'ต้องการ'), t('Use', 'ใช้'), t('Checked', 'ตรวจเมื่อ'), t('Cost', 'ต้นทุน')], [
  [t('One owner of a value', 'ค่าที่มีเจ้าของคนเดียว'), t('Ownership', 'ความเป็นเจ้าของ'), t('At compile time', 'ตอน compile'), t('None', 'ไม่มี')],
  [t('To read or change without taking', 'อ่านหรือแก้โดยไม่เอาไป'), '<code>&amp;</code>, <code>&amp;mut</code>', t('At compile time', 'ตอน compile'), t('None, apart from one check when two list elements are lent to one call', 'ไม่มี ยกเว้นการตรวจหนึ่งครั้งเมื่อยืมสมาชิก list สองตัวในการเรียกเดียว')],
  [t('Graphs, parent links, cycles', 'กราฟ ลิงก์กลับหาแม่ วงวน'), '<code>Arena</code> + <code>Handle</code>', t('At run time, on each use', 'ตอนรัน ทุกครั้งที่ใช้'), t('A comparison of generations', 'การเทียบเลข generation หนึ่งครั้ง')],
  [t('Several owners', 'หลายเจ้าของ'), '<code>Shared&lt;T&gt;</code>', t('Counted at run time', 'นับตอนรัน'), t('A count, and a copy on write', 'การนับ และการคัดลอกเมื่อแก้')],
])}

<h2 id="ownership">${t('Ownership', 'ความเป็นเจ้าของ')}</h2>
<p>${t('Moving is the default for values that own memory. Numbers, <code>bool</code>, and handles are copied. A type with <code>impl Drop</code> runs its own code when its owner ends, so files and connections close by themselves on every way out, a <code>?</code> included.', 'ค่าที่ถือหน่วยความจำจะถูกย้ายเป็นค่าเริ่มต้น ส่วนตัวเลข <code>bool</code> และ handle จะถูกคัดลอก ชนิดที่มี <code>impl Drop</code> จะรันโค้ดของตัวเองเมื่อเจ้าของจบ ไฟล์และการเชื่อมต่อจึงปิดเองทุกทางออก รวมถึงทาง <code>?</code>')}</p>
${example(ctx.web, t, 'ownership')}

<h2 id="borrows">${t('Borrows', 'การยืม')}</h2>
<p>${t('A borrow cannot be stored, so it never outlives the statement or block it was made in, and the compiler has nothing to track across the program. A function may return a borrow of what it was lent. The caller then treats the result as a borrow of <b>every</b> borrowed argument. That is stricter than needed in some programs, and it is the price of a signature with no lifetimes.', 'การยืมเก็บไว้ไม่ได้ จึงไม่มีวันอยู่นานกว่าคำสั่งหรือบล็อกที่สร้างมัน compiler จึงไม่ต้องติดตามข้ามทั้งโปรแกรม ฟังก์ชันคืนการยืมของสิ่งที่ได้รับมาได้ และผู้เรียกจะถือว่าผลลัพธ์ยืมจาก argument ที่ถูกยืม<b>ทุกตัว</b> บางโปรแกรมจะถูกตรวจเข้มเกินจำเป็น นี่คือราคาของ signature ที่ไม่มี lifetime')}</p>
${block(`fn name_of(user: &User) -> &String {
    return &user.name
}

let name = name_of(&user)
user.age = 32        // refused while \`name\` is still used below
print(name)`, 'nexus')}

<h2 id="arenas">${t('Arenas and handles', 'Arena และ handle')}</h2>
<p>${t('An arena keeps its values in slots, each with a generation number. A handle carries the slot and the generation it was made for. When a value is removed the generation moves on, so an old handle no longer matches, also if a new value has taken the same slot.', 'arena เก็บค่าเป็นช่อง แต่ละช่องมีเลข generation handle จำทั้งช่องและ generation ตอนที่สร้าง เมื่อลบค่า generation จะเลื่อนไป handle เก่าจึงไม่ตรงอีก แม้มีค่าใหม่มาใช้ช่องเดิม')}</p>
<div class="diagram"><table class="slots"><caption>${t('A stale handle is caught by its generation', 'handle เก่าถูกจับได้จากเลข generation')}</caption><tr><th>${t('slot', 'ช่อง')}</th><td>0</td><td>1</td><td>2</td></tr><tr><th>${t('value', 'ค่า')}</th><td>a</td><td class="hot">e</td><td>d</td></tr><tr><th>${t('generation', 'เลข generation')}</th><td>1</td><td class="hot">2</td><td>1</td></tr></table><p><code>handle(slot 1, generation 1)</code> ≠ <b>generation 2</b></p></div>
${example(ctx.web, t, 'arena')}

<h2 id="shared">Shared&lt;T&gt;</h2>
<p>${t('Reference counted, with copy on write: no owner sees a write of another, so shared data is read only unless it holds a mutex, an atomic, or a channel.', 'นับจำนวนผู้ถือ และคัดลอกเมื่อมีการแก้ เจ้าของหนึ่งจะไม่เห็นการแก้ของอีกคน ข้อมูลที่แบ่งกันจึงอ่านได้อย่างเดียว เว้นแต่ภายในเป็น mutex, atomic หรือ channel')}</p>

<h2 id="runtime-checks">${t('Checks that stop the program', 'การตรวจที่ทำให้โปรแกรมหยุด')}</h2>
<ul>
<li>${t('An index outside a list or string.', 'index เกินขอบของ list หรือ string')}</li>
<li>${t('Integer overflow. <code>+%</code>, <code>-%</code>, and <code>*%</code> wrap on purpose.', 'จำนวนเต็ม overflow (ถ้าต้องการให้วนค่าให้ใช้ <code>+%</code>, <code>-%</code>, <code>*%</code>)')}</li>
<li>${t('A handle whose value was removed.', 'handle ของค่าที่ถูกลบแล้ว')}</li>
<li>${t('A division by zero.', 'การหารด้วยศูนย์')}</li>
<li>${t('A pop from an empty list.', 'การ pop จาก list ว่าง')}</li>
<li>${t('A failed <code>assert</code>.', '<code>assert</code> ไม่ผ่าน')}</li>
</ul>
<p>${t('The program prints the reason with file and line and exits with code 101. That is in <code>main</code>. Inside <code>task.attempt</code> the call returns the reason as a value instead; a task that fails ends alone; the HTTP server answers 500. In all three, what was held is released.', 'โปรแกรมพิมพ์สาเหตุพร้อมไฟล์และบรรทัด แล้วจบด้วย exit code 101 กรณีนี้คือใน <code>main</code> ส่วนใน <code>task.attempt</code> การเรียกจะส่งสาเหตุกลับมาเป็นค่าแทน task ที่พังจบเฉพาะตัวมัน และ HTTP server ตอบ 500 ทั้งสามกรณีคืนทุกอย่างที่ถืออยู่')}</p>

<h2 id="unsafe">${t('The edge: unsafe', 'ขอบเขต: unsafe')}</h2>
<p>${t('C functions are called from <code>unsafe</code> blocks and checked against their headers. The compiler cannot check what C does. <code>nexus get</code> and <code>nexus list</code> report the <code>unsafe</code> blocks, headers, and C files of every package.', 'การเรียกฟังก์ชัน C ต้องอยู่ในบล็อก <code>unsafe</code> และถูกตรวจเทียบกับ header compiler ตรวจไม่ได้ว่าโค้ด C ทำอะไร <code>nexus get</code> และ <code>nexus list</code> จะรายงานบล็อก <code>unsafe</code> header และไฟล์ C ของทุกแพ็กเกจ')}</p>
`),

  page('how-it-works/concurrency/',
    { en: 'Concurrency and servers', th: 'การทำงานพร้อมกันและ server' },
    { en: 'One rule keeps threads apart, and the language had it before it had threads.', th: 'กฎข้อเดียวแยก thread ออกจากกัน และภาษามีกฎนี้อยู่ก่อนจะมี thread' },
    (t, lang) => `
<h2 id="rule">${t('The rule', 'กฎ')}</h2>
<p>${t('A thread reaches a value only through the state of the function it runs. That state is owned, and the function gets it as <code>&amp;State</code>. No safe code can write through a <code>&amp;</code> borrow, so any type may cross to another thread. There are no <code>Send</code> or <code>Sync</code> markers.', 'thread เข้าถึงค่าได้ผ่าน state ของฟังก์ชันที่มันรันเท่านั้น state นั้นมีเจ้าของ และฟังก์ชันได้รับเป็น <code>&amp;State</code> โค้ดปลอดภัยเขียนผ่านการยืมแบบ <code>&amp;</code> ไม่ได้ ดังนั้นทุกชนิดข้ามไป thread อื่นได้ โดยไม่ต้องมีตัวกำกับ <code>Send</code> หรือ <code>Sync</code>')}</p>
<h2 id="groups">${t('Tasks belong to a group', 'task อยู่ใน group')}</h2>
<p>${t('The group waits for its tasks when its block ends, on every path out. No task outlives the function that started it.', 'group จะรอ task ของตนเมื่อจบบล็อก ไม่ว่าออกทางไหน จึงไม่มี task ใดอยู่นานกว่าฟังก์ชันที่สร้างมัน')}</p>
${example(ctx.web, t, 'tasks')}
${table([t('Function', 'ฟังก์ชัน'), t('For', 'ใช้ทำ')], [
  ['<code>task.start</code>, <code>start_with</code>', t('Run work on a thread.', 'รันงานบน thread')],
  ['<code>task.spawn</code>, <code>join</code>', t('Run work and take its result.', 'รันงานแล้วรับผลลัพธ์')],
  ['<code>task.map</code>', t('Apply a function to a list on several threads; results in order.', 'ใช้ฟังก์ชันกับทั้ง list บนหลาย thread ผลลัพธ์เรียงตามลำดับ')],
  ['<code>task.each</code>', t('Change the elements of a borrowed list where they are.', 'แก้สมาชิกของ list ที่ยืมมา โดยไม่ย้ายออก')],
  ['<code>task.stop</code>, <code>stop_after</code>', t('Ask tasks to stop. Waits that can answer "nothing" return at once.', 'ขอให้ task หยุด การรอที่ตอบว่าไม่มีค่าได้จะคืนทันที')],
  ['<code>task.attempt</code>, <code>supervise</code>', t('Get a failure back as a value; run a failed task again.', 'รับความผิดพลาดกลับมาเป็นค่า และรัน task ที่พังใหม่')],
])}
<h2 id="sharing">${t('Changing shared data', 'การแก้ข้อมูลร่วมกัน')}</h2>
<p>${t('A <code>sync.Mutex</code> owns its value: the only way to it is <code>sync.with</code>, which holds the lock while your function runs. A borrow cannot be stored, so none escapes the lock. An <code>Atomic</code> is a number without a lock; a <code>Channel</code> hands values from one thread to another.', '<code>sync.Mutex</code> เป็นเจ้าของค่าของมันเอง ทางเดียวที่เข้าถึงได้คือ <code>sync.with</code> ซึ่งถือ lock ไว้ขณะรันฟังก์ชันของคุณ และเพราะการยืมเก็บไม่ได้ จึงไม่มีการยืมหลุดออกนอก lock <code>Atomic</code> คือตัวเลขที่ไม่ต้องใช้ lock ส่วน <code>Channel</code> ส่งค่าระหว่าง thread')}</p>
${note(t('The compiler does not prevent deadlock. Take one mutex at a time, or always in the same order.', 'compiler ไม่ได้ป้องกัน deadlock ให้ถือ mutex ทีละตัว หรือถือตามลำดับเดิมเสมอ'))}
<h2 id="server">${t('How the HTTP server waits', 'HTTP server รออย่างไร')}</h2>
<ol class="flow">
<li>${t('One thread watches the sockets with <code>kqueue</code> or <code>epoll</code>.', 'thread เดียวเฝ้า socket ด้วย <code>kqueue</code> หรือ <code>epoll</code>')}</li>
<li>${t('A quiet connection waits there and holds no thread.', 'การเชื่อมต่อที่เงียบรออยู่ตรงนั้น ไม่ถือ thread')}</li>
<li>${t('When a request arrives, a thread runs the handler.', 'เมื่อมี request เข้ามา จึงให้ thread รัน handler')}</li>
<li>${t('Slow reads and writes go back to the watching thread. A finished thread waits one second for more work.', 'การอ่านเขียนที่ช้ากลับไปให้ thread ที่เฝ้า socket thread ที่เสร็จงานรองานใหม่ 1 วินาที')}</li>
</ol>
<p>${t('With 10,000 idle connections and 16 clients asking, the NEXUS server used 58.6 MB and 1 thread on an Apple M4 Max; the figures for Rust with a thread per connection and for Go are on the', 'เมื่อมีการเชื่อมต่อว่าง 10,000 เส้นและ client 16 ตัวยิง request พร้อมกัน server ของ NEXUS ใช้ 58.6 MB และ 1 thread บน Apple M4 Max ตัวเลขของ Rust แบบ thread ต่อการเชื่อมต่อและของ Go อยู่ที่หน้า')} <a href="${href(lang, 'benchmarks/')}">${t('benchmarks page', 'ผลวัด')}</a>.</p>
<h2 id="push">${t('Sending to a connection that waits', 'ส่งไปยังการเชื่อมต่อที่รออยู่')}</h2>
<p>${t('A connection that waits can have a mailbox, made with <code>net.mailbox</code>. The connection owns it, and any task that holds a sender posts to it with <code>net.post</code>. The post wakes the connection, so no thread waits for it meanwhile. The mailbox has a limit in bytes, and <code>post</code> never waits.', 'การเชื่อมต่อที่รออยู่มี mailbox ได้ สร้างด้วย <code>net.mailbox</code> การเชื่อมต่อเป็นเจ้าของ และ task ใดที่ถือ sender ส่งข้อความเข้าไปได้ด้วย <code>net.post</code> การส่งจะปลุกการเชื่อมต่อขึ้นมา ระหว่างนั้นจึงไม่มี thread ต้องรอ mailbox จำกัดขนาดเป็น byte และ <code>post</code> ไม่ต้องรอ')}</p>
${block(`fn prices(feed: &Feed, request: &mut http.Request) -> http.Response {
    let box = net.mailbox(64 * 1024)
    subscribe(feed, net.sender(&box))
    http.events(box)                 // 200, text/event-stream
}

// in any task
net.post(&subscriber, http.event("price", &string_from("101.5")))`, 'nexus')}
${table([t('Built on it', 'สิ่งที่สร้างบนกลไกนี้'), t('For', 'ใช้ทำ')], [
  ['<code>http.streamed</code>, <code>http.events</code>', t('An answer sent in parts, and server-sent events.', 'คำตอบที่ส่งทีละส่วน และ server-sent events')],
  ['<code>std/net/websocket</code>', t('WebSocket on the HTTP server. The defaults check the origin and who is signed in, and limit sizes and rates.', 'WebSocket บน HTTP server ค่าตั้งต้นตรวจ origin และผู้ใช้ที่ลงชื่อเข้าใช้ พร้อมจำกัดขนาดและอัตราการส่ง')],
  ['<code>std/net/pubsub</code>', t('Rooms by name. A room is not made without a function that says who may join and publish.', 'ห้องที่เรียกตามชื่อ สร้างห้องไม่ได้ถ้าไม่มีฟังก์ชันที่บอกว่าใครเข้าร่วมและส่งข้อความได้')],
])}
<p>${t('All of this is on one machine. A program can also open a socket to another server, with <code>websocket.connect</code>, or <code>wss.connect</code> over TLS. On Linux ARM64 in Docker, one event posted to 10,000 waiting clients reached the last of them after 16.4 ms, and in Elixir after 16.9 ms, with 51 MB held against 356 MB.', 'ทั้งหมดนี้ทำงานในเครื่องเดียว โปรแกรมเปิด socket ไปหา server อื่นได้ด้วย <code>websocket.connect</code> หรือ <code>wss.connect</code> ผ่าน TLS จากการวัดบน Linux ARM64 ใน Docker event เดียวที่ส่งให้ client ที่รออยู่ 10,000 ตัว ถึงตัวสุดท้ายใน 16.4 ms ส่วน Elixir ใช้ 16.9 ms โดย NEXUS ใช้หน่วยความจำ 51 MB เทียบกับ 356 MB')}</p>
<h2 id="look">${t('A look into the running program', 'มองเข้าไปในโปรแกรมที่กำลังรัน')}</h2>
<p>${t('A program that calls <code>inspect.open</code> answers on a file of the machine: which tasks there are, what each waits for and since when, memory, connections, and queues. A slow request leads to the tasks that it waits for.', 'โปรแกรมที่เรียก <code>inspect.open</code> จะตอบคำถามผ่านไฟล์ในเครื่อง ว่ามี task อะไรบ้าง แต่ละตัวรออะไรและรอมานานเท่าไร รวมถึงหน่วยความจำ การเชื่อมต่อ และคิว request ที่ช้าจึงพาไปถึง task ที่มันกำลังรอ')}</p>
${block(`$ curl --unix-socket /run/app/look http://app/
TASK    FROM    AGE         DOES              STATE
1027    0       1.00 s      GET /slow/7       waits 1.00 s for its tasks: 2049, 2050
2049    1027    1.00 s                        waits 1.00 s to read from 127.0.0.1 64654
2050    1027    1.00 s                        waits 951 ms for a lock that task 2049 had`, 'text')}
<p>${t('Only the user of the program and the administrator can connect to the file, and it is not on the network.', 'เฉพาะผู้ใช้ที่รันโปรแกรมและผู้ดูแลเครื่องเท่านั้นที่ต่อกับไฟล์นี้ได้ และไฟล์นี้ไม่ได้อยู่บนเครือข่าย')} (<a href="${href(lang, 'docs/34-running-it/')}">${t('the design', 'เอกสารออกแบบ')}</a>)</p>
<h2 id="trace">${t('One request followed', 'ตามรอย request เดียว')}</h2>
<p>${t('After <code>trace.open</code>, each request is a trace: the server, the statements, and the requests to other programs are parts of it, through every task that was started for it, and with the header <code>traceparent</code> on to the next service. The lines of the log have the same number. <code>std/trace/otlp</code> sends it to Jaeger, Tempo, or a collector of OpenTelemetry.', 'หลังเรียก <code>trace.open</code> แต่ละ request จะเป็น trace หนึ่งชุด มีทั้งส่วนของ server คำสั่ง SQL และ request ที่ส่งไปยังโปรแกรมอื่น ตามไปได้ทุก task ที่ถูกเริ่มเพื่อ request นั้น และต่อไปยัง service ถัดไปผ่าน header <code>traceparent</code> บรรทัดใน log มีหมายเลขเดียวกัน ส่วน <code>std/trace/otlp</code> ส่งข้อมูลไปยัง Jaeger, Tempo หรือ collector ของ OpenTelemetry')}</p>
${block(`let tracer = trace.open(otlp.sender("shop", &string_from("http://127.0.0.1:4318")))?

fn price(order: &Order) -> i64 {
    let part = trace.begin("price")    // ends where the function ends
    ...
}`)}
<p>${t('No header, no body, no parameter of a statement, and nothing after the <code>?</code> of a path goes out. A program that opens no tracer pays nothing that could be measured.', 'header, body, พารามิเตอร์ของคำสั่ง SQL และส่วนหลัง <code>?</code> ของ path ไม่ถูกส่งออกไป โปรแกรมที่ไม่เปิด tracer ไม่เสียต้นทุนเท่าที่วัดได้')} (<a href="${href(lang, 'docs/34-running-it/')}">${t('the design', 'เอกสารออกแบบ')}</a>)</p>
<h2 id="replace">${t('A new version without a dropped connection', 'เปลี่ยนรุ่นโดยไม่ตัดการเชื่อมต่อ')}</h2>
<p>${t('With <code>std/service</code>, the signal <code>SIGTERM</code> ends a server after it has answered what it was asked, and <code>SIGUSR2</code> starts the new program with the listener of the old one. The old one stops when the new one says that it is ready. If the new one fails before that, the old one goes on.', 'เมื่อใช้ <code>std/service</code> สัญญาณ <code>SIGTERM</code> จะจบ server หลังตอบ request ที่รับมาแล้วจนครบ ส่วน <code>SIGUSR2</code> จะเริ่มโปรแกรมรุ่นใหม่โดยรับ listener ต่อจากรุ่นเดิม รุ่นเดิมหยุดเมื่อรุ่นใหม่แจ้งว่าพร้อม ถ้ารุ่นใหม่พังก่อนถึงตอนนั้น รุ่นเดิมทำงานต่อ')}</p>
${block(`let running = service.open()?
let listener = service.listen(&running, &string_from("0.0.0.0"), 8080)?
service.ready(&running)
http.run(listener, handler, http.limits())`)}
<p>${t('In the test, 64 connections ask without a pause over HTTP/1.1 and HTTP/2 while the server is replaced 20 times, and every request that was sent is answered. What a program holds in memory does not go along, and a WebSocket has to connect again.', 'ในการทดสอบ การเชื่อมต่อ 64 เส้นส่ง request ต่อเนื่องผ่าน HTTP/1.1 และ HTTP/2 ระหว่างที่เปลี่ยน server 20 ครั้ง และทุก request ที่ส่งไปได้รับคำตอบ ข้อมูลที่โปรแกรมเก็บในหน่วยความจำไม่ได้ตามไปด้วย และ WebSocket ต้องเชื่อมต่อใหม่')} (<a href="${href(lang, 'docs/34-running-it/')}">${t('the design', 'เอกสารออกแบบ')}</a>)</p>
<h2 id="limits">${t('Limits', 'ข้อจำกัด')}</h2>
<ul>
<li>${t('Tasks share a few system threads. Starting one from another task and waiting for it took about 1.2 µs on an Apple M4 Max. A task that computes without waiting keeps its thread; the others go on on another one after 10 to 15 ms.', 'task ใช้ thread ของระบบร่วมกันไม่กี่ตัว การเริ่ม task จากอีก task และรอผลใช้เวลาราว 1.2 µs บน Apple M4 Max task ที่คำนวณโดยไม่รออะไรจะครอง thread ของมันไว้ ส่วนตัวอื่นไปทำงานต่อบน thread อื่นหลัง 10 ถึง 15 ms')}</li>
<li>${t('A failed check ends its task or answers 500, and the program goes on. Out of memory, a stack that overflows, a failure inside a <code>Drop</code> or in a function that C called still end the program.', 'ถ้าตรวจไม่ผ่าน จะจบเฉพาะ task นั้นหรือตอบ 500 แล้วโปรแกรมทำงานต่อ แต่หน่วยความจำหมด, stack ล้น, ความผิดพลาดใน <code>Drop</code> หรือในฟังก์ชันที่ C เรียก ยังทำให้โปรแกรมหยุดทั้งตัว')} (<a href="${href(lang, 'docs/26-failure-isolation/')}">M8</a>)</li>
<li>${t('A task cannot hold a borrow of its own.', 'task ถือการยืมของตัวเองไม่ได้')}</li>
</ul>
`),

  page('how-it-works/packages/',
    { en: 'Packages and tools', th: 'แพ็กเกจและเครื่องมือ' },
    { en: 'One command builds, tests, fetches, documents, and serves.', th: 'คำสั่งเดียวทั้ง build ทดสอบ ดาวน์โหลด ทำเอกสาร และเปิดเว็บแพ็กเกจ' },
    (t, lang) => `
<h2 id="mod">nexus.mod</h2>
<p>${t('A directory with a <code>nexus.mod</code> is a package. The file names the path others import it by and the versions it requires.', 'โฟลเดอร์ที่มี <code>nexus.mod</code> คือแพ็กเกจ ไฟล์นี้ระบุ path ที่คนอื่นใช้ import และเวอร์ชันของสิ่งที่ต้องใช้')}</p>
${block(`module github.com/someone/shop
main cmd/shop.nx
require github.com/someone/textkit v1.2.0
require github.com/someone/local ../local`, 'text', 'nexus.mod')}
<h2 id="get">${t('Fetching', 'การดาวน์โหลด')}</h2>
<p>${t('<code>nexus get</code> fetches a git tag into <code>~/.nexus/pkg</code>. A build reads from there and never from the network. <code>nexus.sum</code> keeps a SHA-256 for each version; <code>nexus get</code> refuses a package whose sum differs, so a moved tag is noticed.', '<code>nexus get</code> ดึง git tag มาเก็บใน <code>~/.nexus/pkg</code> การ build อ่านจากที่นั่นและไม่ต่อเน็ต <code>nexus.sum</code> เก็บ SHA-256 ของแต่ละเวอร์ชัน ถ้าค่าไม่ตรง <code>nexus get</code> จะปฏิเสธ จึงรู้ได้เมื่อมีคนย้าย tag')}</p>
<div class="diagram flow-row"><span>${t('git host', 'git host')}</span><i></i><span>nexus serve<small>${t('optional proxy', 'proxy (เลือกใช้)')}</small></span><i></i><span>~/.nexus/pkg</span><i></i><span>${t('your build', 'การ build')}</span></div>
<h2 id="serve">nexus serve</h2>
<p>${t('A site with the documentation of packages, and a proxy that <code>nexus get</code> can use through <code>NEXUS_PROXY</code>. It speaks plain HTTP, so it belongs behind a server that adds TLS. A public instance is not running yet.', 'เว็บแสดงเอกสารของแพ็กเกจ และเป็น proxy ให้ <code>nexus get</code> ใช้ผ่าน <code>NEXUS_PROXY</code> รองรับ HTTP ธรรมดา จึงต้องอยู่หลัง server ที่เพิ่ม TLS ยังไม่มีเครื่องสาธารณะเปิดให้บริการ')}</p>
<h2 id="limits">${t('What it does not do', 'สิ่งที่ยังทำไม่ได้')}</h2>
<ul>
<li>${t('One version of a package per program. A conflict is an error.', 'หนึ่งโปรแกรมใช้แพ็กเกจได้เวอร์ชันเดียว ถ้าขัดกันถือเป็น error')}</li>
<li>${t('A version is a git tag. No branches, commits, or ranges.', 'เวอร์ชันคือ git tag เท่านั้น ไม่รองรับ branch, commit หรือช่วงเวอร์ชัน')}</li>
<li>${t('A build does not check sums; <code>nexus get</code> does.', 'การ build ไม่ตรวจ sum ส่วน <code>nexus get</code> ตรวจ')}</li>
</ul>
<p><a href="${href(lang, 'docs/cli/')}">${t('All commands', 'คำสั่งทั้งหมด')}</a></p>
`),

  page('how-it-works/quality/',
    { en: 'Testing and safety limits', th: 'การทดสอบและขอบเขตความปลอดภัย' },
    { en: 'What is checked today, and what nobody has checked.', th: 'ตอนนี้ตรวจอะไรแล้ว และอะไรที่ยังไม่มีใครตรวจ' },
    (t) => `
<h2 id="checked">${t('What runs on every change', 'สิ่งที่รันทุกครั้งที่แก้โค้ด')}</h2>
${table([t('Check', 'การตรวจ'), t('Detail', 'รายละเอียด')], [
  ['<code>cargo test</code>', t('Programs that must run, programs that must be rejected, the tests of the library and packages, and the examples of the guides. macOS Apple Silicon and Linux x86-64.', 'โปรแกรมที่ต้องรันผ่าน โปรแกรมที่ต้องถูกปฏิเสธ ชุดทดสอบของไลบรารีและแพ็กเกจ และตัวอย่างในคู่มือ บน macOS Apple Silicon และ Linux x86-64')],
  [t('Sanitizers', 'Sanitizer'), t('The address sanitizer checks the C code and the generated code.', 'address sanitizer ตรวจทั้งโค้ด C และโค้ดที่ compiler สร้าง')],
  [t('Fuzzer', 'Fuzzer'), t('Coverage-guided inputs to what reads outside bytes: JSON, HTTP, JWT, database and AWS answers.', 'ป้อนข้อมูลแบบ coverage-guided ให้ส่วนที่อ่านข้อมูลจากภายนอก ได้แก่ JSON, HTTP, JWT คำตอบจากฐานข้อมูลและ AWS')],
  [t('Real servers', 'Server จริง'), t('PostgreSQL, MySQL, and Redis in containers, restarted under load; AWS against a stand-in (moto).', 'PostgreSQL, MySQL และ Redis ใน container พร้อม restart ระหว่างมีโหลด ส่วน AWS ทดสอบกับตัวจำลอง moto')],
])}
<h2 id="not">${t('What has not been checked', 'สิ่งที่ยังไม่ได้ตรวจ')}</h2>
<ul>
<li>${t('No one outside the project has reviewed the compiler, the protocols, or the use of OpenSSL.', 'ยังไม่มีคนนอกโครงการตรวจ compiler, protocol หรือการใช้ OpenSSL')}</li>
<li>${t('The signing code of ML-DSA has not been reviewed for timing leaks.', 'โค้ดลงลายเซ็น ML-DSA ยังไม่ได้ตรวจเรื่องการรั่วไหลผ่านเวลาทำงาน')}</li>
<li>${t('The fuzzer does not reach WebSocket yet. Its tests speak the protocol byte by byte, and the Autobahn test suite is run by hand, not in CI.', 'fuzzer ยังไม่ครอบคลุม WebSocket ชุดทดสอบของมันส่งข้อมูลตาม protocol ทีละ byte และชุดทดสอบ Autobahn ต้องรันด้วยมือ ไม่ได้รันใน CI')}</li>
<li>${t('There is no formal specification or proof of the borrow rules.', 'ยังไม่มีข้อกำหนดแบบเป็นทางการหรือการพิสูจน์กฎการยืม')}</li>
</ul>
`),
];
