import { table, href, REPO } from '../ui.mjs';

export default () => [{
  path: 'status/',
  section: 'status/',
  toc: true,
  title: { en: 'Status and roadmap', th: 'สถานะและแผนงาน' },
  lead: { en: 'NEXUS is experimental. The architecture documents are a proposal, and the compiler implements part of it.', th: 'NEXUS เป็นงานทดลอง เอกสารสถาปัตยกรรมคือข้อเสนอ และ compiler สร้างได้บางส่วนแล้ว' },
  body: (t, lang) => {
    const done = `<span class="state done">${t('Built', 'สร้างแล้ว')}</span>`;
    const partly = `<span class="state partly">${t('Built in part', 'สร้างบางส่วน')}</span>`;
    const no = `<span class="state">${t('Not built', 'ยังไม่สร้าง')}</span>`;
    return `
<h2 id="now">${t('What works today', 'สิ่งที่ใช้ได้แล้ว')}</h2>
<ul>
<li>${t('Ownership, borrows, arenas and handles, <code>Shared</code>, generics, traits with static dispatch, <code>Option</code> and <code>Result</code>, C FFI, <code>Drop</code>.', 'ความเป็นเจ้าของ การยืม arena และ handle, <code>Shared</code>, generic, trait แบบ static dispatch, <code>Option</code> และ <code>Result</code>, เรียก C และ <code>Drop</code>')}</li>
<li>${t('Packages with <code>nexus get</code>, <code>nexus.sum</code>, <code>nexus doc</code>, and <code>nexus serve</code>.', 'ระบบแพ็กเกจ: <code>nexus get</code>, <code>nexus.sum</code>, <code>nexus doc</code> และ <code>nexus serve</code>')}</li>
<li>${t('A standard library with HTTP/1.1, HTTP/2, gzip, TLS, JSON, cryptography, SQL, MySQL, Redis, and AWS. PostgreSQL, SQLite, and JWT as packages.', 'ไลบรารีมาตรฐานที่มี HTTP/1.1, HTTP/2, gzip, TLS, JSON, การเข้ารหัส, SQL, MySQL, Redis และ AWS ส่วน PostgreSQL, SQLite และ JWT เป็นแพ็กเกจ')}</li>
<li>${t('A message from any task to a connection that waits, answers sent in parts, server-sent events, WebSocket as server and client, and publish and subscribe.', 'task ใดก็ส่งข้อความไปยังการเชื่อมต่อที่รออยู่ได้ ส่งคำตอบทีละส่วน server-sent events, WebSocket ทั้งฝั่ง server และ client และ publish/subscribe')}</li>
<li>${t('Threads owned by groups, a mutex, atomics, channels, and cancellation.', 'thread ที่มี group เป็นเจ้าของ mutex, atomic, channel และการสั่งหยุด')}</li>
<li>${t('A failure that does not end the program: <code>task.attempt</code> returns from a failed call, a task that fails ends alone, the HTTP server answers 500 for a failed handler, <code>task.supervise</code> runs a failed task again, and a handler can be given a time limit.', 'ความผิดพลาดไม่ทำให้โปรแกรมหยุดทั้งตัว: <code>task.attempt</code> กลับออกมาจากการเรียกที่ผิดพลาด task ที่พังจบเฉพาะตัวมัน HTTP server ตอบ 500 เมื่อ handler พัง <code>task.supervise</code> รัน task ที่พังใหม่ และจำกัดเวลาของ handler ได้')}</li>
<li>${t('The compiler runs on macOS Apple Silicon and Linux x86-64.', 'compiler ใช้ได้บน macOS Apple Silicon และ Linux x86-64')}</li>
</ul>
<h2 id="plan">${t('Production plan', 'แผนสู่การใช้งานจริง')}</h2>
<p>${t('The target of the plan: a REST service with JSON, signed tokens, and a SQL database, behind a proxy that speaks TLS, HTTP/2, and HTTP/3.', 'เป้าหมายของแผน คือ REST service ที่มี JSON, token ที่ลงลายเซ็น และฐานข้อมูล SQL อยู่หลัง proxy ที่ทำ TLS, HTTP/2 และ HTTP/3')}</p>
${table([t('Step', 'ขั้น'), t('Contents', 'เนื้อหา'), t('State', 'สถานะ'), t('Left to do', 'ที่ยังต้องทำ')], [
  ['M0', t('What the language needs for the rest', 'สิ่งที่ภาษาต้องมีก่อน'), done, '—'],
  ['M1', t('Encodings, hashes, JWT', 'การเข้ารหัสข้อมูล hash และ JWT'), done, t('A repository of its own for JWT', 'แยก JWT ไปอยู่ repository ของตัวเอง')],
  ['M2', t('Time, files, network, HTTP/1.1', 'เวลา ไฟล์ เครือข่าย HTTP/1.1'), done, '—'],
  ['M3', t('SQL interface and SQLite', 'ส่วนต่อประสาน SQL และ SQLite'), done, t('A repository of its own for the SQLite driver', 'แยกไดรเวอร์ SQLite ไปอยู่ repository ของตัวเอง')],
  ['M4', t('Concurrency', 'การทำงานพร้อมกัน'), done, t('A borrow held by any task of a group', 'ให้ task ใด ๆ ใน group ถือการยืมได้')],
  ['M5', t('TLS, PostgreSQL, MySQL', 'TLS, PostgreSQL, MySQL'), done, t('A review from outside the project; a repository of its own for the PostgreSQL driver', 'ให้คนนอกโครงการตรวจทาน และแยกไดรเวอร์ PostgreSQL ไปอยู่ repository ของตัวเอง')],
  ['M6', 'HTTP/2', done, t(`A review from outside; the speed of gRPC calls by the client, which <a href="${href(lang, 'docs/33-http2/')}">the measurement beside Go</a> found behind`, `ให้คนนอกโครงการตรวจทาน และความเร็วของการเรียก gRPC จาก client ซึ่ง<a href="${href(lang, 'docs/33-http2/')}">การวัดเทียบกับ Go</a> พบว่ายังตามหลัง`)],
  ['M7', 'HTTP/3', no, t('All of it, only if a user needs it', 'ทั้งหมด ทำเมื่อมีผู้ใช้ต้องการ')],
  ['M8', t('A failure that does not end the program', 'ความผิดพลาดที่ไม่ทำให้โปรแกรมหยุดทั้งตัว'), done, t('A review from outside the project; injecting failures on Linux x86-64 and in the other cases the design lists', 'ให้คนนอกโครงการตรวจทาน และการจำลองความผิดพลาดบน Linux x86-64 รวมถึงกรณีอื่นที่เอกสารออกแบบระบุไว้')],
  ['M9', t('A connection another task can write to', 'การเชื่อมต่อที่ task อื่นเขียนได้'), done, t('A review from outside', 'ให้คนนอกโครงการตรวจทาน')],
  ['M10', t('WebSocket, publish and subscribe', 'WebSocket และ publish/subscribe'), done, t('A review from outside', 'ให้คนนอกโครงการตรวจทาน')],
  ['M11', t('Tasks that cost little', 'task ต้นทุนต่ำ'), done, t(`A review from outside; a borrow held by any task of a group, and closures. Tasks share a few threads by default (<a href="${href(lang, 'docs/31-light-tasks/')}">the design</a>)`, `ให้คนนอกโครงการตรวจทาน การยืมที่ task ใดก็ได้ของ group ถือไว้ และ closure ตอนนี้ task ใช้ thread ร่วมกันไม่กี่ตัวเป็นค่าเริ่มต้น (<a href="${href(lang, 'docs/31-light-tasks/')}">เอกสารออกแบบ</a>)`)],
  ['M12', t('Running it, several machines', 'การดูแลระบบและหลายเครื่อง'), partly, t(`Several machines, after 1.0. The look into the running program, the tracing of one request, and a new version of a server without a dropped connection are built (<a href="${href(lang, 'docs/34-running-it/')}">the design</a>)`, `การทำงานหลายเครื่อง ซึ่งทำหลัง 1.0 ส่วนการมองเข้าไปในโปรแกรมที่กำลังรัน การตามรอย request เดียว และการเปลี่ยนรุ่นของ server โดยไม่ตัดการเชื่อมต่อสร้างแล้ว (<a href="${href(lang, 'docs/34-running-it/')}">เอกสารออกแบบ</a>)`)],
])}
<p><a href="${href(lang, 'docs/24-production-plan/')}">${t('The full plan', 'อ่านแผนฉบับเต็ม')}</a></p>
<h2 id="next">${t('What comes next', 'งานถัดไป')}</h2>
<ol>
<li>${t('Speed: small requests, the gRPC server, and loops that compute are done. Small functions of other files, which are not put inline, are left to look at.', 'ความเร็ว: ปรับการตอบ request เล็ก server gRPC และ loop ที่คำนวณแล้ว ที่ยังเหลือให้ดูคือ function เล็กที่อยู่คนละไฟล์ ซึ่งยังไม่ถูก inline')}</li>
<li>${t('M12: several machines, after 1.0.', 'M12: การทำงานหลายเครื่อง ทำหลัง 1.0')}</li>
<li>${t('M7: HTTP/3, once a user needs it.', 'M7: HTTP/3 เมื่อมีผู้ใช้ต้องการ')}</li>
</ol>
<p>${t('Until M7 is there, a proxy in front speaks HTTP/3 to browsers.', 'ก่อนที่ M7 จะเสร็จ ใช้ proxy ด้านหน้าพูด HTTP/3 กับ browser')}</p>
<h2 id="open">${t('Open questions', 'คำถามที่ยังเปิดอยู่')}</h2>
<ul>
<li>${t('Go developers have not tried the tutorial. If the borrow rules cannot be taught, the design has to change.', 'ยังไม่มีนักพัฒนา Go ลองบทเรียน ถ้าสอนกฎการยืมไม่ได้ การออกแบบต้องเปลี่ยน')}</li>
<li>${t('The project owner has not confirmed the target user, the thesis, or the names.', 'เจ้าของโครงการยังไม่ได้ยืนยันกลุ่มผู้ใช้เป้าหมาย สมมติฐานหลัก และชื่อต่าง ๆ')}</li>
<li>${t('There is no formatter or language server, a build does not check package sums, <code>nexus serve</code> runs on no public machine, and Windows is not supported.', 'ยังไม่มี formatter และ language server การ build ไม่ตรวจ sum ของแพ็กเกจ <code>nexus serve</code> ยังไม่ได้เปิดบนเครื่องสาธารณะ และยังไม่รองรับ Windows')}</li>
<li>${t('The name NEXUS has not been checked for availability or trademarks.', 'ยังไม่ได้ตรวจว่าชื่อ NEXUS ใช้ได้หรือชนเครื่องหมายการค้า')}</li>
<li>${t('The repository has no license file, so reuse of the code is not granted yet.', 'repository ยังไม่มีไฟล์ license จึงยังไม่ได้ให้สิทธิ์นำโค้ดไปใช้ต่อ')}</li>
<li>${t('There are no files to download yet (the tag <code>v0.3.0</code> is there for <code>nexus get</code>), and nobody outside the project has reviewed the code.', 'ยังไม่มีไฟล์ให้ดาวน์โหลด (tag <code>v0.3.0</code> มีไว้สำหรับ <code>nexus get</code>) และยังไม่มีคนนอกโครงการตรวจทานโค้ด')}</li>
</ul>
<h2 id="help">${t('Take part', 'ร่วมโครงการ')}</h2>
<p><a href="${REPO}">${t('Source on GitHub', 'ซอร์สบน GitHub')}</a> · <a href="${REPO}/issues">${t('Report a problem', 'แจ้งปัญหา')}</a> · <a href="${href(lang, 'learn/')}#next">${t('Try the exercise', 'ลองแบบฝึกหัด')}</a></p>
`;
  },
}];
