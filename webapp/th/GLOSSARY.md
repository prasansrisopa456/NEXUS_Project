# How the Thai of this site is written

The reader is a Thai developer who reads technical English with some effort. They should understand the page at the first reading and never need the English to make sense of it.

## Voice

- Say what the English says, all of it, and nothing more. No summary, no sentence left out, no explanation of your own.
- Write Thai as a Thai engineer would, not word by word. Split a long English sentence when Thai reads better. No ครับ or ค่ะ. "you" is คุณ, or left out.
- Keep the strength of each statement: "may" is อาจ, "must" is ต้อง, "never" is ไม่มีวัน or ไม่เคย, "not proved" stays not proved.
- No space between Thai words; a space between Thai and an English word or a number, and between sentences.

## Kept in English

Code and everything in backticks, names of files, commands, products, languages, standards (RFC 6455, OWASP), units (ms, KiB), and the words a Thai developer says in English:

compiler, runtime, backend, frontend, IR, parser, type checker, linker, package, module, registry, proxy, thread, task, group, mutex, lock, channel, atomic, deadline, data race, deadlock, scheduler, garbage collector, lifetime, ownership (or ความเป็นเจ้าของ), arena, handle, region, generic, trait, struct, enum, field, function, method, closure, server, client, request, response, header, body, handshake, socket, connection, frame, cookie, token, session, origin, timeout, buffer, cache, log, test, benchmark, sanitizer, fuzzer, CI, commit, push, release, driver, pool, transaction, query, middleware, router, handler, publish, subscribe.

## Words with a Thai form

| English | Thai |
|---|---|
| memory safety | ความปลอดภัยด้านหน่วยความจำ |
| memory | หน่วยความจำ |
| borrow (noun) | การยืม |
| move (of a value) | การย้าย |
| owner | เจ้าของ |
| free (memory) | คืนหน่วยความจำ |
| drop (a value) | ทำลายค่า (drop) |
| concurrency | การทำงานพร้อมกัน |
| standard library | ไลบรารีมาตรฐาน |
| design document | เอกสารออกแบบ |
| proposal | ข้อเสนอ |
| stage, milestone | ขั้น, milestone |
| measured | วัดแล้ว |
| not built | ยังไม่ได้สร้าง |
| refuse | ปฏิเสธ; of the compiler: ไม่ยอมให้ผ่าน |
| fail, failure (of a call or a task) | fail, ความผิดพลาด |
| program that stops | โปรแกรมหยุด |
| check | ตรวจ |
| limit | ขีดจำกัด |
| default | ค่าเริ่มต้น |
| done when | ถือว่าเสร็จเมื่อ |
| kill criterion | เกณฑ์หยุดโครงการ |
| exit criteria | เกณฑ์จบ |

## Headings

Translate headings. A heading that is a name stays as it is (`std/net`, `Option`, a command). In the API pages the group headings are: Types = ชนิดข้อมูล, Functions = ฟังก์ชัน, Constants = ค่าคงที่, Traits = Trait, Methods = เมธอด. The name of a declaration (`#### name`) stays.

## Form

- Keep the Markdown as it is: the same headings at the same depths, the same number of paragraphs, list items, and table rows, in the same order.
- Leave each line `@@code@@` where it stands, with its indent.
- Keep every link's address as it is, `#anchor` included. Translate the words of the link.
- Keep every number as digits, and every `name` in backticks.
