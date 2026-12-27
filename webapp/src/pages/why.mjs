import { example, table, href } from '../ui.mjs';

export default (ctx) => [{
  path: 'why/',
  section: 'why/',
  toc: true,
  title: { en: 'Why NEXUS', th: 'ทำไมต้อง NEXUS' },
  lead: { en: 'The question the project has to answer: why would a developer choose this over Rust, Go, Zig, Swift, or Mojo?', th: 'คำถามที่โครงการต้องตอบให้ได้: ทำไมนักพัฒนาจะเลือกภาษานี้แทน Rust, Go, Zig, Swift หรือ Mojo' },
  body: (t, lang) => `
<h2 id="for-whom">${t('Who it is for', 'ออกแบบมาเพื่อใคร')}</h2>
<p>${t('Backend and infrastructure developers who want native speed and memory safety, who find lifetime annotations too costly for everyday service code, and who want a stronger guarantee than a garbage collector with possible data races.', 'นักพัฒนา backend และ infrastructure ที่ต้องการความเร็วระดับ native และความปลอดภัยด้านหน่วยความจำ รู้สึกว่าการเขียน lifetime มีต้นทุนสูงเกินไปสำหรับงาน service ทั่วไป และต้องการการรับประกันที่แข็งแรงกว่าภาษาที่มี garbage collector แต่ยังเกิด data race ได้')}</p>
<p>${t('Game, GPU, distributed, and embedded developers are not the target of version 1.0.', 'งานเกม GPU ระบบกระจาย และ embedded ยังไม่ใช่กลุ่มเป้าหมายของรุ่น 1.0')}</p>

<h2 id="thesis">${t('The thesis', 'สมมติฐานหลัก')}</h2>
<p>${t('Memory safety and freedom from data races, without lifetime annotations and without a tracing garbage collector. Three parts make it work:', 'ปลอดภัยด้านหน่วยความจำและไม่มี data race โดยไม่ต้องเขียน lifetime และไม่ใช้ tracing garbage collector ประกอบด้วยสามส่วน')}</p>
<ol>
<li>${t('<b>Unique ownership with moves</b> for values that own resources.', '<b>ความเป็นเจ้าของแบบคนเดียวและการย้าย</b> สำหรับค่าที่ถือทรัพยากร')}</li>
<li>${t('<b>Second-class borrows.</b> A borrow is passed down into a call. It is not stored in a field and does not outlive its source.', '<b>การยืมแบบ second-class</b> ส่งลงไปในการเรียกฟังก์ชันได้ แต่เก็บลง field ไม่ได้ และมีอายุไม่เกินต้นทาง')}</li>
<li>${t('<b>Arenas and handles</b> for graph-shaped or long-lived data, and <code>Shared&lt;T&gt;</code> for counted sharing.', '<b>Arena และ handle</b> สำหรับข้อมูลรูปกราฟหรือข้อมูลอายุยาว และ <code>Shared&lt;T&gt;</code> สำหรับการแบ่งกันใช้แบบนับจำนวนเจ้าของ')}</li>
</ol>

<h2 id="compare">${t('Beside Rust and Go', 'เทียบกับ Rust และ Go')}</h2>
${table(['', 'NEXUS', 'Rust', 'Go'], [
  [t('Frees memory', 'การคืนหน่วยความจำ'), t('At the end of the owner', 'เมื่อเจ้าของจบ'), t('At the end of the owner', 'เมื่อเจ้าของจบ'), t('Garbage collector', 'Garbage collector')],
  [t('Lifetimes to write', 'ต้องเขียน lifetime'), t('None', 'ไม่ต้อง'), t('Where the compiler cannot infer them', 'เมื่อ compiler อนุมานไม่ได้'), t('None', 'ไม่ต้อง')],
  [t('A reference in a struct', 'เก็บ reference ใน struct'), t('No. Use a handle or <code>Shared</code>', 'ไม่ได้ ใช้ handle หรือ <code>Shared</code>'), t('Yes, with lifetimes', 'ได้ พร้อม lifetime'), t('Yes', 'ได้')],
  [t('Data races', 'Data race'), t('Refused by the compiler', 'compiler ไม่ยอมให้เกิด'), t('Refused by the compiler', 'compiler ไม่ยอมให้เกิด'), t('Possible', 'เกิดได้')],
  [t('Concurrency', 'การทำงานพร้อมกัน'), t('Threads owned by a group', 'thread ที่มี group เป็นเจ้าของ'), t('Threads and async', 'thread และ async'), t('Goroutines', 'Goroutine')],
  [t('Maturity', 'ความพร้อม'), t('Experiment', 'งานทดลอง'), t('Production', 'ใช้งานจริง'), t('Production', 'ใช้งานจริง')],
])}

<h2 id="price">${t('What you give up', 'สิ่งที่ต้องแลก')}</h2>
<ul>
<li>${t('Some patterns that Rust writes with stored references need a handle, a copy, or <code>unsafe</code> here.', 'รูปแบบบางอย่างที่ Rust เขียนด้วยการเก็บ reference ต้องใช้ handle การ copy หรือ <code>unsafe</code> แทน')}</li>
<li>${t('There is no iterator value and no <code>filter().map()</code>. A loop with an <code>if</code> is how it is written.', 'ไม่มี iterator และไม่มี <code>filter().map()</code> ให้เขียนเป็น loop กับ <code>if</code>')}</li>
<li>${t('There is no stable ABI, no second backend, and no domain runtime before 1.0.', 'ก่อน 1.0 ยังไม่มี ABI ที่คงที่ ไม่มี backend ตัวที่สอง และไม่มี runtime เฉพาะทาง')}</li>
</ul>
<p>${t('The restriction in one example. This program moves a value and then uses the old name:', 'ดูข้อจำกัดนี้จากตัวอย่าง โปรแกรมนี้ย้ายค่าไปแล้วยังใช้ชื่อเดิม')}</p>
${example(ctx.web, t, 'moved')}

<h2 id="kill">${t('When the project would stop', 'เงื่อนไขที่จะหยุดโครงการ')}</h2>
<p>${t('The project states in advance what would show the idea to be wrong. It stops or is re-scoped if:', 'โครงการกำหนดไว้ล่วงหน้าว่าอะไรจะพิสูจน์ว่าแนวคิดนี้ผิด และจะหยุดหรือปรับขอบเขตใหม่ถ้า')}</p>
<ul>
<li>${t('the borrow rule rejects common service code without a clear rewrite that can be taught;', 'กฎการยืมปฏิเสธโค้ด service ทั่วไป โดยไม่มีวิธีเขียนใหม่ที่ชัดเจนและสอนกันได้')}</li>
<li>${t('handles cost more than about 10 to 15% of throughput against equivalent Rust;', 'handle ทำให้ throughput ด้อยกว่า Rust ที่ทำงานเดียวกันเกินประมาณ 10 ถึง 15%')}</li>
<li>${t('the rules cannot be explained to a Go developer in a short tutorial.', 'อธิบายกฎให้นักพัฒนา Go เข้าใจด้วยบทเรียนสั้น ๆ ไม่ได้')}</li>
</ul>
<p>${t('After v0.3 no criterion said stop. One of the three, the tutorial with Go developers, has not been tested. The evaluation is in', 'หลังรุ่น 0.3 ยังไม่มีเกณฑ์ใดบอกให้หยุด แต่หนึ่งในสามข้อ คือการทดลองสอนนักพัฒนา Go ยังไม่ได้ทำ ผลประเมินอยู่ใน')} <a href="${href(lang, 'docs/22-v0.3-evaluation/')}">${t('the v0.3 evaluation', 'เอกสารประเมินรุ่น 0.3')}</a>.</p>
`,
}];
