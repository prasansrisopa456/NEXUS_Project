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
<li>${t('A standard library with HTTP/1.1, TLS, JSON, cryptography, SQL, MySQL, Redis, and AWS.', 'ไลบรารีมาตรฐานที่มี HTTP/1.1, TLS, JSON, การเข้ารหัส, SQL, MySQL, Redis และ AWS')}</li>
<li>${t('Threads owned by groups, a mutex, atomics, channels, and cancellation.', 'thread ที่มี group เป็นเจ้าของ mutex, atomic, channel และการสั่งหยุด')}</li>
<li>${t('A failure that does not end the program: <code>task.attempt</code> returns from a failed call, a task that fails ends alone, the HTTP server answers 500 for a failed handler, and <code>task.supervise</code> runs a failed task again.', 'ความผิดพลาดไม่ทำให้โปรแกรมหยุดทั้งตัว: <code>task.attempt</code> กลับออกมาจากการเรียกที่ผิดพลาด task ที่พังจบเฉพาะตัวมัน HTTP server ตอบ 500 เมื่อ handler พัง และ <code>task.supervise</code> รัน task ที่พังใหม่')}</li>
</ul>
<h2 id="plan">${t('Production plan', 'แผนสู่การใช้งานจริง')}</h2>
<p>${t('The target of the plan: a REST service with JSON, signed tokens, and a SQL database, behind a proxy that speaks TLS.', 'เป้าหมายของแผน คือ REST service ที่มี JSON, token ที่ลงลายเซ็น และฐานข้อมูล SQL อยู่หลัง proxy ที่ทำ TLS')}</p>
${table([t('Step', 'ขั้น'), t('Contents', 'เนื้อหา'), t('State', 'สถานะ'), t('Left to do', 'ที่ยังต้องทำ')], [
  ['M0', t('What the language needs for the rest', 'สิ่งที่ภาษาต้องมีก่อน'), done, t('A common error type', 'ชนิด error กลาง')],
  ['M1', t('Encodings, hashes, JWT', 'การเข้ารหัสข้อมูล hash และ JWT'), done, t('Fetch a package from a real git host, which has never been done', 'ดึงแพ็กเกจจาก git host จริง ซึ่งยังไม่เคยทำ')],
  ['M2', t('Time, files, network, HTTP/1.1', 'เวลา ไฟล์ เครือข่าย HTTP/1.1'), partly, t('A time limit for a handler, gzip, an answer sent in parts', 'จำกัดเวลาของ handler, gzip และการส่งคำตอบเป็นส่วน ๆ')],
  ['M3', t('SQL interface and SQLite', 'ส่วนต่อประสาน SQL และ SQLite'), done, t('A repository of its own for the SQLite driver', 'แยกไดรเวอร์ SQLite ไปอยู่ repository ของตัวเอง')],
  ['M4', t('Concurrency', 'การทำงานพร้อมกัน'), done, t('A borrow held by any task of a group', 'ให้ task ใด ๆ ใน group ถือการยืมได้')],
  ['M5', t('TLS, PostgreSQL, MySQL', 'TLS, PostgreSQL, MySQL'), done, t('A review from outside the project', 'ให้คนนอกโครงการตรวจทาน')],
  ['M6', 'HTTP/2', no, t('All of it', 'ทั้งหมด')],
  ['M7', 'HTTP/3', no, t('All of it, only if a user needs it', 'ทั้งหมด ทำเมื่อมีผู้ใช้ต้องการ')],
  ['M8', t('A failure that does not end the program', 'ความผิดพลาดที่ไม่ทำให้โปรแกรมหยุดทั้งตัว'), partly, t('The review (stage 8 of 8) and a time limit for a handler', 'การตรวจทาน (ขั้นที่ 8 จาก 8) และการจำกัดเวลาของ handler')],
  ['M9', t('A connection another task can write to', 'การเชื่อมต่อที่ task อื่นเขียนได้'), no, t('All of it', 'ทั้งหมด')],
  ['M10', t('WebSocket, publish and subscribe', 'WebSocket และ publish/subscribe'), no, t('All of it', 'ทั้งหมด')],
  ['M11', t('Tasks that cost little', 'task ต้นทุนต่ำ'), partly, t('Tasks that are not threads; a design comes first', 'task ที่ไม่ใช่ thread โดยต้องออกแบบก่อน')],
  ['M12', t('Operating it, several machines', 'การดูแลระบบและหลายเครื่อง'), no, t('All of it', 'ทั้งหมด')],
])}
<p><a href="${href(lang, 'docs/24-production-plan/')}">${t('The full plan', 'อ่านแผนฉบับเต็ม')}</a></p>
<h2 id="next">${t('What comes next', 'งานถัดไป')}</h2>
<ol>
<li>${t('Finish M8: review it by trying to make a program leak, hang, or see a half-changed value, and limit the time of a handler.', 'ทำ M8 ให้ครบ: ตรวจทานโดยพยายามทำให้โปรแกรมรั่ว ค้าง หรือเห็นค่าที่แก้ค้างครึ่งทาง และจำกัดเวลาของ handler')}</li>
<li>${t('M9, then M10: send to a waiting connection, then WebSocket and publish and subscribe.', 'M9 แล้ว M10: ส่งข้อมูลหาการเชื่อมต่อที่รออยู่ จากนั้น WebSocket และ publish/subscribe')}</li>
<li>${t('M11, then M12: tasks that cost little, then running it and several machines.', 'M11 แล้ว M12: task ต้นทุนต่ำ จากนั้นการดูแลระบบและหลายเครื่อง')}</li>
</ol>
<p>${t('M6 and M7 run beside these; a proxy in front covers both until then.', 'M6 และ M7 ทำคู่ขนานไป ระหว่างนี้ใช้ proxy ด้านหน้าแทนได้')}</p>
<h2 id="open">${t('Open questions', 'คำถามที่ยังเปิดอยู่')}</h2>
<ul>
<li>${t('Go developers have not tried the tutorial. If the borrow rules cannot be taught, the design has to change.', 'ยังไม่มีนักพัฒนา Go ลองบทเรียน ถ้าสอนกฎการยืมไม่ได้ การออกแบบต้องเปลี่ยน')}</li>
<li>${t('The name NEXUS has not been checked for availability or trademarks.', 'ยังไม่ได้ตรวจว่าชื่อ NEXUS ใช้ได้หรือชนเครื่องหมายการค้า')}</li>
<li>${t('The repository has no license file, so reuse of the code is not granted yet.', 'repository ยังไม่มีไฟล์ license จึงยังไม่ได้ให้สิทธิ์นำโค้ดไปใช้ต่อ')}</li>
<li>${t('No version has been released, and nobody outside the project has reviewed the code.', 'ยังไม่ได้ออกรุ่นใด และยังไม่มีคนนอกโครงการตรวจทานโค้ด')}</li>
</ul>
<h2 id="help">${t('Take part', 'ร่วมโครงการ')}</h2>
<p><a href="${REPO}">${t('Source on GitHub', 'ซอร์สบน GitHub')}</a> · <a href="${REPO}/issues">${t('Report a problem', 'แจ้งปัญหา')}</a> · <a href="${href(lang, 'learn/')}#next">${t('Try the exercise', 'ลองแบบฝึกหัด')}</a></p>
`;
  },
}];
