<!-- source: 005391d7ffebf992 -->
# 24 — แผน: package ที่ service ใน production ต้องใช้

**สถานะ:** เป็นแผน เขียนเมื่อ 2026-12-26 ตามคำขอของเจ้าของโปรเจกต์ M0 ถึง M6 และ M8 ถึง M11 สร้างแล้ว พร้อมสามจากสี่ขั้นของ M12; M7 ยังไม่เริ่ม M8 ถึง M12 เพิ่มเข้ามาเมื่อ 2026-12-27 จากการเปรียบเทียบกับ Erlang/Elixir เอกสารนี้ระบุว่าระหว่างภาษาตามที่เป็นอยู่กับ service ที่ใครสักคนจะรันใน production ได้ยังขาดอะไร และลำดับที่จะสร้างมัน ขนาดของงานเป็นการประมาณโดยคนที่เขียน compiler ไม่ใช่การวัด

เอกสารนี้ไม่ได้แทนที่ `16-roadmap-and-team.md` แต่เติม Phase 4 ถึง 6 ของเอกสารนั้นด้วย package โดยระบุชื่อ

## สถานะปัจจุบัน (Where it stands)

ณ 2026-12-28 คำว่า "สร้างแล้ว" หมายถึงโค้ดอยู่ใน repository นี้และ test ของมันผ่านใน CI; ยังไม่มีคนนอกโปรเจกต์รีวิวส่วนใดเลย

| ขั้น | อะไร | สถานะ | ที่เหลือต้องทำ |
|---|---|---|---|
| M0 | สิ่งที่ภาษาต้องมีสำหรับส่วนที่เหลือ | สร้างแล้ว | ไม่มี; error หลายชนิดมีข้อตกลงร่วม และไม่มีชนิดกลาง (`std/README.md`) |
| M1 | Encoding, hash, `jwt` | สร้างแล้ว | `jwt` ใน repository ของตัวเอง |
| M2 | เวลา, ไฟล์, เครือข่าย, HTTP/1.1 | สร้างแล้ว | ไม่มี |
| M3 | interface ของ SQL และ SQLite | สร้างแล้ว | `sqlite` ใน repository ของตัวเอง |
| M4 | การทำงานพร้อมกัน | สร้างแล้ว สามขั้น | การยืมที่ task ใดก็ได้ของ group ถือไว้ (ร่างไว้ใน `31-light-tasks.md` หัวข้อที่ 10 ยังไม่ได้ตรวจ); task ที่ไม่ใช่ thread คือ M11 |
| M5 | TLS, PostgreSQL, MySQL | สร้างแล้ว | การรีวิว protocol ทั้งสองและการใช้ OpenSSL โดยคนภายนอก; `postgres` ใน repository ของตัวเอง |
| M6 | HTTP/2 | สร้างแล้ว ห้าขั้น รวมการวัดด้วย: server บน nghttp2 ที่พูด HTTP/1.1 ด้วย และ client ทั้งคู่มีทั้งแบบมีและไม่มี TLS และมีสิ่งที่ gRPC ต้องใช้ (`33-http2.md`) | การตรวจทานจากคนนอก; ความเร็วของการเรียก gRPC จาก client (หัวข้อที่ 8 ในเอกสารนั้น) |
| M7 | HTTP/3 | ยังไม่เริ่ม | ทั้งหมด และทำก็ต่อเมื่อมีผู้ใช้ต้องการ |
| M8 | ความผิดพลาดที่ไม่ทำให้โปรแกรมจบ | สร้างแล้ว รีวิวภายในโปรเจกต์แล้ว | การรีวิวจากภายนอก; สิ่งที่ `26-failure-isolation.md` หัวข้อที่ 17 ยังระบุว่าไม่ครอบคลุม ซึ่งรวมถึง x86-64 |
| M9 | connection ที่ task อื่นเขียนใส่ได้ | สร้างแล้ว สี่ขั้น รวมการวัดด้วย (`29-waiting-connections.md`) | การรีวิวจากภายนอก |
| M10 | WebSocket, publish และ subscribe | สร้างแล้ว สี่ขั้น รวมการวัดด้วย (`30-websocket-pubsub.md`) | การรีวิวจากภายนอก |
| M11 | task ที่มีต้นทุนต่ำ | สร้างแล้ว: task ที่ใช้ thread ร่วมกันเป็นค่าเริ่มต้น สร้างในสี่ขั้น และผ่านเกณฑ์หยุดโครงการแล้ว; `NEXUS_TASKS=0` ให้แต่ละ task มี thread ของตัวเองเหมือนเดิม (`31-light-tasks.md`) | การรีวิวจากภายนอก; การยืมที่ task ใดก็ได้ของ group ถือไว้ และ closure |
| M12 | การรันระบบ, หลายเครื่อง | สร้างแล้วสามจากสี่ขั้น: การมองเข้าไปในโปรแกรมที่กำลังรัน, การ trace request หนึ่งตัว และการเปลี่ยน server เป็น version ใหม่โดยไม่มี connection หลุด (`34-running-it.md`) | หลายเครื่อง ทำหลัง 1.0; การ review จากภายนอก |

**ต่อไป ตามลำดับที่เจ้าของให้ไว้เมื่อ 2026-12-30:**

1. ความเร็วของสิ่งที่มีอยู่แล้ว ส่วนแรกเสร็จแล้ว: task อยู่กับ worker ตัวเดิม และ server ตอบ request เล็กได้มากกว่าเดิมถึง 52% (`31-light-tasks.md` หัวข้อที่ 7.5) ส่วนที่สองก็เสร็จแล้ว: server gRPC ตอบข้อความใน 512 call ที่เปิดค้างได้ 2.2 เท่าของเดิม ซึ่งเท่ากับที่ Go ทำได้ (หัวข้อที่ 7.6 ในเอกสารนั้น) ที่ยังเหลือให้ดูคือ loop ที่คำนวณ ซึ่งการตรวจ overflow มีต้นทุนมากที่สุดเมื่อเทียบกับ Rust
2. หลัง 1.0: ขั้นที่ 4 ของ M12 คือหลายเครื่อง ตามที่ `08-distributed-systems.md` จัดไว้ เจ้าของตัดสินเรื่องนี้เมื่อ 2026-12-30
3. M7 เมื่อมีผู้ใช้ต้องการ เจ้าของยืนยันเรื่องนี้ในวันเดียวกัน

ก่อนที่ M7 จะเสร็จ proxy ด้านหน้าพูด HTTP/3 กับ browser ให้ ก่อนหน้านี้เจ้าของให้ทำ milestone ก่อนการปรับจูนความเร็ว

**เรื่องที่ค้างอยู่นอกเหนือจาก milestone** ไม่มีข้อไหนเป็นโค้ดของ milestone และหลายข้ออาจเปลี่ยนได้ว่า milestone ควรเป็นอะไร

- ยังไม่มีนักพัฒนา Go คนไหนได้ลองบทสอน (`22-v0.3-evaluation.md` เกณฑ์หยุดโครงการข้อที่สาม)
- เจ้าของยังไม่ได้ยืนยันผู้ใช้เป้าหมาย, แนวคิดหลัก หรือชื่อต่างๆ (`00-positioning.md`) และคำถามข้อ 1 ถึง 4 ของหัวข้อที่ 11
- ยังไม่มีไฟล์ license และชื่อ NEXUS ยังไม่ได้ตรวจว่าใช้ได้หรือติดเครื่องหมายการค้าหรือไม่
- ยังไม่มีอะไรถูก release: หน้า download ของเว็บไซต์ไม่มีไฟล์ tag เดียวที่มีคือ `v0.3.0` ซึ่งมีไว้สำหรับ `nexus get`
- ไม่มี formatter หรือ language server, checksum ไม่ได้ถูกตรวจทุกครั้งที่ build และ `nexus serve` ไม่ได้รันอยู่บนเครื่องสาธารณะเครื่องไหน
- ยังไม่รองรับ Windows
- `27-cognitive-standard.md` และ `28-teacher-system.md` เป็นข้อเสนอที่รอคำตอบจากเจ้าของ; ไม่มีสิ่งใดในนั้นถูกสร้าง

## 1. ภาษาอยู่ตรงไหนแล้ว

| สิ่งที่มี | สิ่งที่ไม่มี |
|---|---|
| compiler สำหรับ macOS Apple Silicon และ Linux x86-64 พร้อม ownership, การยืม, arena, generic, trait แบบ static dispatch, `Option`/`Result`, `for`, C FFI, operator ระดับ bit และ destructor (`Drop`) | task ที่ไม่ใช่ thread ตั้งแต่ M4 มี thread ที่ group เป็นเจ้าของและถูก group สั่งให้หยุดได้, mutex ที่เป็นเจ้าของค่าของมัน, ตัวเลข atomic, channel และ connection ที่รอได้โดยไม่ใช้ thread (`std/task`, `std/sync`, `std/net`, `25-concurrency-threads.md`) |
| Package: `nexus.mod`, `nexus get`, `nexus.sum`, `nexus doc`, `nexus serve` | package ที่อยู่ใน repository ของตัวเอง: `jwt`, `sqlite` และ `postgres` ดึงจาก repository นี้ |
| ไลบรารีมาตรฐาน `std/` ที่โปรแกรม import ได้โดยไม่ต้องมี `require`: encoding, gzip, JSON, hash map, SHA-1, SHA-2, SHA-3, HMAC, ML-DSA, random byte, `io`, `fs`, `os`, `time`, `log` | byte ในฐานะชนิดข้อมูล, ชนิด error กลาง, struct ที่เติมค่าจาก JSON ตามชื่อ field |
| `std/net`, `std/net/http` และ `std/net/https`: TCP, UDP, การค้นชื่อ; HTTP/1.1 server พร้อม router และ middleware; client; TLS 1.2 และ 1.3 สำหรับทั้งสองฝั่ง `std/net/http2` และ `std/net/https2`: handler ชุดเดียวกันบน HTTP/2 และ HTTP/1.1 พอร์ตเดียวกัน และ client แบบไม่มีและมี TLS | HTTP/3, zstd และ brotli, gzip ของ body ระหว่างที่สร้าง |
| `std/crypto/tls`, `rsa`, `ecdsa`, `ed25519`, `x509` บน OpenSSL | |
| `packages/jwt`: รองรับ HS256, HS384, HS512, ML-DSA-44, 65, 87, RS256, ES256, EdDSA, JWKS | การรีวิวโค้ด ML-DSA โดยใครก็ตามนอกโปรเจกต์ |
| `std/database/sql` ซึ่งเป็น interface ของฐานข้อมูล และ driver ที่มี pool: `packages/sqlite`, `packages/postgres`, `std/database/mysql`; `std/database/redis` และ `std/aws` | Migration |
| `examples/service`: REST service ที่ใช้ JSON, JWT และเก็บข้อมูลใน SQLite, PostgreSQL หรือ MySQL วัดเทียบกับ Go บน SQLite | cache หรือ session ใน service; สิ่งที่ thread ของมันแก้ไขร่วมกันจนถึงตอนนี้คือ rate limit และ pool |
| test runner (`nexus test`) และคู่มือที่ชุด test รันตัวอย่างของมันจริง | |
| ความผิดพลาดที่จบแค่หนึ่ง task ไม่ใช่ทั้งโปรแกรม, คำตอบ 500 สำหรับ handler ที่ fail และ `task.supervise` (`26-failure-isolation.md`) | |
| การมองเข้าไปในโปรแกรมที่กำลังรัน, การตาม request หนึ่งตัวผ่าน task ของมันและต่อไปยังโปรแกรมอื่น และการเปลี่ยน server เป็น version ใหม่โดยไม่มี request หลุด (`34-running-it.md`) | Metrics |
| การส่งข้อความจาก task ใดก็ได้ไปยัง connection ที่กำลังรอ, server-sent events, WebSocket ทั้งฝั่ง server และ client และ publish กับ subscribe (`29-waiting-connections.md`, `30-websocket-pubsub.md`) | สิ่งอื่นที่ Erlang/Elixir มีสำหรับ server ที่รันยาวนาน: หลายเครื่อง (M12) |

ตารางนี้เขียนพร้อมกับแผน และปรับให้เป็นปัจจุบันหลังขั้นที่สามของ M12

## 2. เป้าหมาย

แผนสำหรับ "package ทุกตัว" ไม่มีวันจบ แผนนี้จึงมีเป้าหมายที่รันได้จริง:

> REST service ที่ใช้ body เป็น JSON, token ที่ลงลายเซ็นเป็น JWT และฐานข้อมูล SQL อยู่หลัง reverse proxy ซึ่งพูด TLS, HTTP/2 และ HTTP/3 กับโลกภายนอก

แต่ละ milestone ด้านล่างจบโดยมีส่วนหนึ่งของ service นั้นรันอยู่ package ที่ service ไม่ต้องใช้อยู่ในหัวข้อที่ 7 ต่อจากตัวที่ต้องใช้

## 3. ก่อนและควบคู่กับแผนนี้

สองเรื่องจาก `22-v0.3-evaluation.md` ยังค้างอยู่ และทั้งสองอาจเปลี่ยนภาษาที่อยู่ใต้ package เหล่านี้:

- นักพัฒนา Go ยังไม่ได้ลองบทสอน (ข้อแนะนำที่ 3) ถ้าสอนกฎการยืมไม่ได้ ก็เท่ากับเขียน package ให้ภาษาที่ต้องเปลี่ยน
- เจ้าของยังไม่ได้ยืนยันผู้ใช้เป้าหมาย, แนวคิดหลัก และชื่อต่างๆ (ข้อแนะนำที่ 4)

Milestone 1 ถึง 3 เริ่มได้เลยอย่างปลอดภัย: มันเล็ก เป็นผู้ใช้จริงกลุ่มแรกของคำสั่งเกี่ยวกับ package และการเขียนมันก็เป็นหลักฐานของเกณฑ์หยุดโครงการข้อแรกในตัว Milestone 4 คือการทำงานพร้อมกัน ไม่ควรเริ่มก่อนสองประเด็นข้างบนจะได้ข้อยุติ เพราะเป็นครึ่งหลังของแนวคิดหลักและเป็นส่วนที่ทำใหม่ได้แพงที่สุด

แต่มันก็เริ่มไปก่อนแล้ว: เจ้าของเป็นคนสั่ง ทั้งที่สองประเด็นยังค้างอยู่ ขั้นแรกสร้างแล้ว (หัวข้อที่ 5, M4) และความเสี่ยงที่ระบุตรงนี้ยังอยู่: ถ้ากฎการยืมเปลี่ยนหลังจากนักพัฒนา Go ได้ลองแล้ว ขั้นนั้นจะถูกทำใหม่ตามไปด้วย

## 4. สิ่งที่ต้องตัดสินก่อน

1. **Package อยู่ที่ไหน** Go เก็บ `net/http` และ `crypto` ไว้ในไลบรารีมาตรฐาน ส่วน `mysql` และ `jwt` อยู่ข้างนอก ที่เสนอตรงนี้: package เดียวชื่อ `std` ส่งมาพร้อม compiler และใช้ version ตาม compiler สำหรับ milestone 1 ถึง 6; driver และทุกอย่างในหัวข้อที่ 7 อยู่ใน repository แยกที่มี version ของตัวเอง ตอนที่เขียนข้อความนี้ compiler หา package ที่ไม่อยู่ใน `nexus.mod` ไม่เจอ; ตั้งแต่ M0 มันหา `std` เจอโดยไม่ต้องมีบรรทัดในนั้น driver และ `jwt` อยู่ใน `packages/` จนกว่าจะมี repository ของตัวเอง เปลี่ยนเมื่อ 2026-12-27: เจ้าของขอให้มีการเชื่อมต่อ MySQL, Redis และบริการของ AWS ในไลบรารีมาตรฐาน `mysql` จึงย้ายไปเป็น `std/database/mysql` และ `redis` กับ `aws` เขียนไว้ใน `std`; ส่วน `jwt`, `sqlite` และ `postgres` ยังอยู่ใน `packages/`
2. **เขียนเองหรือห่อ (wrap)** กฎที่เสนอ: เขียนด้วย NEXUS สำหรับสิ่งที่มีค่า test ที่เผยแพร่แล้วและไม่มีเรื่องเวลาทำงานที่ขึ้นกับความลับซึ่งมีผลสำคัญ (encoding, hash, HMAC, protocol); ส่วน cryptography อย่างอื่นทั้งหมด (TLS, RSA, ECDSA, การ hash รหัสผ่าน) ให้ห่อไลบรารี C ที่ผ่านการรีวิวแล้ว `11-standard-library.md` บอกไว้แล้วว่าอย่าประดิษฐ์ cryptography เอง (ตามที่สร้างจริง `std/crypto/pbkdf2` ซึ่งเป็นการ hash รหัสผ่านที่เพิ่มมากับ M3 เขียนขึ้นเองที่นี่ ซึ่งขัดกับกฎข้อนี้)
3. **Package ทำอะไรได้บ้าง** ไลบรารี C ทุกตัวที่ถูกห่อคือ `unsafe` และ `extern` ซึ่ง `nexus get` รายงานอยู่แล้ว ที่เสนอ: package ใน `std` เก็บ `unsafe` ไว้ในหนึ่งไฟล์ต่อหนึ่งไลบรารี C อย่างที่ `examples/http/net.nx` เคยทำ และ `std/net.nx` ทำอยู่

## 5. Milestone

### M0 — สิ่งที่ภาษาต้องมีสำหรับส่วนที่เหลือ

**เสร็จแล้ว โดยมีการเปลี่ยนหนึ่งอย่าง:** ไม่มีชนิดข้อมูลใหม่สำหรับ byte; `String` ก็คือ byte ดู "The production plan, first part" ใน `20-v0.1-scope.md` คำถามว่า interface ของฐานข้อมูลต้องใช้ dynamic dispatch หรือไม่ ได้คำตอบใน M3: ไม่ต้อง สำหรับ error หลายชนิด ได้เขียนข้อตกลงร่วมไว้เมื่อ 2026-12-28 (`std/README.md`, "Errors of several kinds"): `enum` ของโปรแกรมที่ถือ error เหล่านั้น ซึ่ง `?` ใส่ค่าให้ ไม่มีชนิดกลาง

สิ่งที่ต้องตรวจหรือเพิ่มก่อน package ตัวแรก เพราะทุกตัวหลังจากนั้นพึ่งพามัน:

- ชนิดข้อมูลสำหรับ byte ที่แยกจาก `String` ซึ่ง runtime อ่านเข้าและเขียนออกได้โดยไม่ต้องคัดลอก;
- เลขคณิตแบบวนค่าและการหมุน bit สำหรับจำนวน unsigned 32 และ 64 bit เพื่อใช้กับ hash overflow ทำให้โปรแกรมหยุด ส่วน `+%`, `-%`, `*%` จะวนค่า;
- `import "std/..."` โดยไม่ต้องมีบรรทัดใน `nexus.mod`;
- ชนิด error กลาง หรือข้อตกลงร่วมสำหรับ error เพื่อให้ `?` ใช้ข้าม package ได้;
- trait `Reader` และ `Writer` trait มีแค่ static dispatch; interface ของฐานข้อมูลที่เลือก driver ตอนรันต้องใช้ dynamic dispatch หรือไม่ก็การออกแบบที่ไม่ต้องใช้มัน ต้องตัดสินว่าแบบไหน

ถือว่าเสร็จเมื่อ: โปรแกรมหนึ่งอ่าน byte จากไฟล์ผ่าน `Reader`, hash มัน แล้วพิมพ์ค่า hex ออกมา โดยไม่มี `unsafe` นอก `std`

### M1 — Encoding และ hash และ package แรกนอก `std`

**เสร็จแล้ว:** `hex`, `base64`, `json`, `sha1`, `sha256`, `sha512`, `hmac`, `rand` อยู่ใน `std/` และ `jwt` อยู่ใน `packages/jwt` จนกว่าจะมี repository ของตัวเอง ข้อ "ถือว่าเสร็จเมื่อ" ด้านล่างทำได้แล้วเมื่อ 2026-12-28: ด้วย cache เปล่า `nexus get` ดึง `jwt` ที่ tag `v0.3.0` จาก GitHub, test ของมันผ่านในสภาพที่ดึงมา และ `nexus.sum` ที่มีค่าอื่นถูกปฏิเสธ ส่วน `sqlite` และ `postgres` ดึงได้ด้วยวิธีเดียวกัน ดู "The production plan, second part" ใน `20-v0.1-scope.md` และคู่มือ `std/README.md` กับ `packages/jwt/README.md` ที่เพิ่มมากับ M2: `std/crypto/sha3` และ `std/crypto/mldsa` (ML-DSA, FIPS 204) และ `jwt` ลงลายเซ็นด้วย `ML-DSA-44`, `ML-DSA-65`, `ML-DSA-87` ได้ นั่นคือลายเซ็นที่เขียนขึ้นเองที่นี่ ไม่ใช่การห่อไลบรารีที่ผ่านการรีวิว ซึ่งขัดกับการตัดสินใจข้อ 2 ของหัวข้อที่ 4; ตรวจเทียบกับ OpenSSL แล้วแต่ยังไม่ได้รีวิวเรื่องเวลาทำงาน (timing) และส่วนที่สามของ `20-v0.1-scope.md` บอกไว้เช่นนั้น

| Package | เนื้อหา | เขียนหรือห่อ |
|---|---|---|
| `std/encoding/hex` | encode, decode | เขียน |
| `std/encoding/base64` | ชุดตัวอักษรแบบมาตรฐานและแบบ URL ทั้งมีและไม่มี padding | เขียน |
| `std/encoding/json` | ย้าย `examples/json` มา โดยทบทวนเรื่องตัวเลข, escape และขีดจำกัดของความลึกกับขนาด | เขียน |
| `std/crypto/sha256`, `sha1`, `sha512` | hash ตรวจเทียบกับค่าที่เผยแพร่แล้ว | เขียน |
| `std/crypto/hmac` | HMAC บน hash ตัวใดก็ได้ และการเปรียบเทียบแบบใช้เวลาคงที่ | เขียน |
| `std/crypto/rand` | random byte จากระบบปฏิบัติการ (`getrandom`, `arc4random_buf`) | ห่อ |
| `jwt` (repository ของตัวเอง) | ลงลายเซ็นและตรวจ HS256/HS384/HS512; claim `exp`, `nbf`, `iat`, `aud`, `iss`; ปฏิเสธ `alg: none` และ algorithm ที่ผู้เรียกไม่ได้ระบุ | เขียน |

ขนาด: เล็ก ประมาณ 2,000 บรรทัดรวม test

ถือว่าเสร็จเมื่อ: `nexus get` fetch `jwt` จาก git host จริง ซึ่งก่อน 2026-12-28 ยังไม่เคยทำกับ package ใดเลย และมี test ที่ตรวจ token ที่สร้างโดย implementation อื่น

### M2 — เวลา ไฟล์ เครือข่าย และ HTTP/1.1 ในรูป package

**เสร็จแล้ว:** ทุกแถวด้านล่างอยู่ใน `std/` โดยมี `examples/service` เป็น service ของหัวข้อที่ 2 ซึ่งได้ฐานข้อมูลมากับ M3 มันตอบได้ประมาณ 132,000 request ต่อวินาทีโดยตรวจ JWT ทุกครั้ง คิดเป็น 1.50 เท่าของ service เดียวกันที่เขียนด้วย Go (`benchmarks/results/service.md`) gzip มาเมื่อ 2026-12-28: `std/compress/gzip` บน zlib และ middleware `std/net/http/compress` ซึ่งแยกจากตัวอื่น เพื่อให้โปรแกรมที่ไม่ใช้ไม่ต้องมี zlib ขีดจำกัดเวลาของ handler มาพร้อม M8 และ response ที่ส่งเป็นส่วนๆ มาพร้อม M9 ไฟล์, listener และ connection ปิดตัวเองผ่าน `Drop` ซึ่งภาษาได้มาเพื่องานนี้ ดู "The production plan, third part" ใน `20-v0.1-scope.md`

| Package | เนื้อหา | เขียนหรือห่อ |
|---|---|---|
| `std/time` | นาฬิกาจริง (wall clock), นาฬิกาแบบ monotonic, ช่วงเวลา, วันที่แบบ RFC 3339 และแบบ HTTP | ห่อส่วนนาฬิกา ที่เหลือเขียน |
| `std/os`, `std/fs` | argument, environment, exit, ไฟล์, directory; ค่าตั้งจากไฟล์ `.env` (`os.load_env` เทียบได้กับที่ godotenv ทำให้ Go) | ห่อ libc |
| `std/log` | ระดับ log, field แบบมีโครงสร้าง, บรรทัด JSON | เขียน |
| `std/net` | TCP listener และ connection, UDP, การค้นชื่อ, deadline ของการอ่านและเขียน | ห่อ socket |
| `std/net/http` | ย้าย `examples/http` มา: server ที่มี keep-alive, body แบบ chunked, ขีดจำกัดขนาด header และ body, timeout; router; client | เขียน |
| `std/net/http/middleware` | handler ที่ถูกห่อด้วยอีกตัว: log ของ request, request id, การกู้คืนจาก handler ที่ fail, ขีดจำกัดขนาด body และเวลา, CORS, security header, การตรวจ JWT, rate limit ต่อ client, gzip เมื่อมี `compress/gzip` แล้ว | เขียน |

middleware คือ function ที่รับ handler แล้ว return handler อีกตัว ภาษามี function ที่เป็นค่าได้ และมี `bind(state, function)` สำหรับ function ที่มี state ซึ่ง server ใช้กับ handler ของมันอยู่แล้ว; ส่วนการต่อ middleware เป็นสายโดยไม่มี closure จะอ่านง่ายหรือไม่ เป็นหนึ่งในสิ่งที่ milestone นี้จะหาคำตอบ

ขนาด: กลาง ประมาณ 4,000 บรรทัด

ถือว่าเสร็จเมื่อ: service ของหัวข้อที่ 2 ตอบ request ด้วย JSON และตรวจ JWT โดยใช้หนึ่ง thread ต่อ connection อย่างที่ server ใช้ในตอนนั้น และถูกวัดเทียบกับ Go อีกครั้งอย่างใน `20-v0.1-scope.md` ขั้นที่ 7

### M3 — ฐานข้อมูล

**เสร็จแล้ว** มี `std/database/sql` และ `packages/sqlite` แล้ว และ `examples/service` เก็บ user และ note ของมันลงไป statement เป็น `str` ซึ่งโปรแกรมสร้างขึ้นเองไม่ได้ compiler จึงบังคับกฎใน "ถือว่าเสร็จเมื่อ" ด้านล่างให้ service ที่รันกับ thread sanitizer และ address sanitizer รับการอ่านและเขียนจาก 16 client โดยไม่มีรายงานใด (หลังจากนั้นพบว่า: การรันเหล่านั้นตรวจโค้ด C และ runtime ไม่ได้ตรวจโค้ดที่ generate จาก NEXUS ช่องโหว่นี้ปิดหลัง M5 และ test ของ `std` กับของ package รันผ่านสะอาดเมื่อเปิดการตรวจส่วนนั้นแล้ว; ดู "the ninth part" ใน `20-v0.1-scope.md`) มีอย่างหนึ่งที่ไม่เป็นตามแผน: SQLite ต้องมี pool จริงๆ ตอนนั้นเก็บไว้ใน C โดยมี lock กั้น และเป็น NEXUS ตั้งแต่ M4 `sqlite` อยู่ใน repository นี้เช่นเดียวกับ `jwt` ดู "The production plan, fourth part" ใน `20-v0.1-scope.md`

| Package | เนื้อหา | เขียนหรือห่อ |
|---|---|---|
| `std/database/sql` | connection, statement ที่มี parameter, แถวผลลัพธ์, transaction, ค่า null; interface ที่ driver ต้อง implement | เขียน |
| `sqlite` (repository ของตัวเอง) | driver บน `sqlite3` | ห่อ |

SQLite มาก่อนเพราะไม่ต้องใช้เครือข่าย ไม่ต้องใช้ TLS และไม่ต้องมี pool จึงออกแบบ interface เทียบกับ driver จริงได้ก่อนจะไปถึงตัวที่ยาก

ขนาด: กลาง ประมาณ 2,500 บรรทัด

ถือว่าเสร็จเมื่อ: service เก็บและอ่านข้อมูลของมันได้, statement สร้างได้ด้วย parameter เท่านั้น ไม่ใช่ด้วยการต่อข้อความ และ test ทุกตัวรันผ่านสะอาดภายใต้ address sanitizer

### M4 — การทำงานพร้อมกัน (Phase 4 ของ roadmap)

ขั้นที่ใหญ่ที่สุด และเป็นขั้นที่แนวคิดหลักพูดถึง `05-concurrency.md` มีโมเดลอยู่; ยังไม่มีส่วนใดออกแบบโดยละเอียด

- task ที่สังกัด scope และ scope ที่จบเมื่อ task ของมันจบแล้ว;
- กฎว่าอะไรข้ามไปหา task อื่นได้: ค่าที่เป็นเจ้าของถูกย้าย, `Shared` ต้องมีตัวนับแบบ atomic หรือต้องมีชนิดของตัวเอง, การยืมข้ามได้เฉพาะเข้าไปใน scope ที่จบก่อนการยืมจะจบ;
- channel, mutex ที่เป็นเจ้าของสิ่งที่มันปกป้อง, atomic;
- scheduler: เริ่มจาก thread ก่อน แล้วจึงเป็น I/O แบบ non-blocking ด้วย `kqueue` และ `epoll`;
- การยกเลิกและ deadline ที่เข้าไปถึง `std/net`

ขนาด: ใหญ่ มันเปลี่ยน compiler, runtime และ `std/net` ต้องมีเอกสารออกแบบของตัวเอง เกณฑ์หยุดโครงการของตัวเอง และการรีวิวที่พยายามเขียน data race ให้ compiler ยอมรับ อย่างที่การรีวิวการยืมสามครั้งได้ทำ

ถือว่าเสร็จเมื่อ: HTTP server ไม่มี thread ใน C, connection pool เขียนด้วย safe NEXUS และการรีวิวไม่พบ race ที่ถูกยอมรับ

**ขั้นแรกเสร็จแล้ว: thread** มี `std/task` และ `std/sync` แล้ว; loop ที่ accept และ thread ของ `std/net` เป็น NEXUS; ตารางของ rate limit และ pool ของ `packages/sqlite` ต่างเป็นค่าที่อยู่ใน `sync.Mutex` และโค้ด C ของมันหายไปแล้ว ภาษาได้ field แบบ `private` มา ถ้าไม่มีมันจะอ่าน mutex อ้อม lock ได้ และได้ built-in สามตัวสำหรับโค้ด `unsafe` `25-concurrency-threads.md` มีการออกแบบ, กฎสำหรับสิ่งที่ข้าม thread (ค่าทุกค่าข้ามได้ เพราะไม่มีค่าใดเขียนผ่านการยืมแบบ `&` ได้), เกณฑ์หยุดโครงการ และการรีวิว

**ขั้นที่สองเสร็จแล้ว: การสั่งหยุด และ connection ที่ไม่ใช้ thread** task ถูกขอให้หยุดได้ และการรอทุกแบบที่ตอบว่า "ไม่มีอะไร" ได้จะรับรู้คำขอนั้น รวมถึง deadline; `net.serve_turns` เก็บ connection ที่เงียบอยู่ไว้ใน `kqueue` หรือ `epoll` โดยไม่ใช้ thread และ `std/net/http` สร้างอยู่บนมัน generic function กลายเป็นค่าได้ในที่ที่รู้ type argument ของมัน ซึ่งทำให้มี `task.spawn`, `join`, `start_with` และ `map` **ขั้นที่สามเสร็จแล้ว: การให้ยืม และ client ที่ช้า** `task.each` ให้หลาย thread ยืม element ของ list ที่ถูกยืมมา และ client ที่ส่งหรืออ่านช้าไม่เสีย thread เลยและใช้ processor เพียงเล็กน้อย จากรายการข้างบน สิ่งที่เหลือคือการยืมที่ task ใดก็ได้ของ scope ถือไว้; `each` ครอบคลุม element ของ list ส่วน scheduler แบบ green thread ไม่ได้สร้าง: handler ถือ thread ของมันไว้ขณะที่รัน

### M5 — TLS และฐานข้อมูลข้ามเครือข่าย

**เสร็จแล้ว** `examples/service` รันบน PostgreSQL 17 และบน MySQL 8.4 ผ่าน TLS โดยมี pool ไม่เกิน 20 connection และ `scripts/test-databases.sh` restart ฐานข้อมูลแต่ละตัวขณะรับ load จาก 16 client: คำตอบเป็น 503 ระหว่างที่ฐานข้อมูลหายไป, ทุก request กลับมาสำเร็จภายในสองวินาทีหลังจากมันกลับมา และ note ทุกรายการที่ตอบด้วย 201 ยังอยู่ครบ ที่ไม่เป็นตามแผน: ไลบรารีคือ OpenSSL (คำถามข้อ 3 ของหัวข้อที่ 11); HTTPS คือ `std/net/https` ไม่ใช่ส่วนหนึ่งของ `std/net/http` เพื่อให้ HTTP ธรรมดาไม่ต้องใช้ OpenSSL; ลายเซ็นแบบ public key อยู่ใน `jwt/pk` ซึ่งอยู่ข้าง `jwt` ด้วยเหตุผลเดียวกัน; `postgres` และ `mysql` อยู่ใน `packages/` ไม่ใช่ใน repository ของตัวเอง เช่นเดียวกับ `jwt` และ `sqlite`; และ `postgres` prepare statement แต่ละคำสั่งตอนที่ส่ง โดยไม่เก็บไว้เลย ขณะที่ `mysql` เก็บไว้ 32 ตัว ยังไม่มีคนนอกโปรเจกต์รีวิว protocol ทั้งสองหรือการใช้ OpenSSL หลังจากนั้นได้รัน fuzzer กับข้อมูลที่ server ส่งให้ driver ทั้งสอง พบข้อผิดพลาดในแต่ละตัวหนึ่งจุด แก้แล้วทั้งคู่ (ส่วนที่เก้าของ `20-v0.1-scope.md`); OpenSSL ไม่ได้ถูก fuzz ที่นี่ ดู "The production plan, eighth part" ใน `20-v0.1-scope.md` (หลังจากนั้น: `mysql` คือ `std/database/mysql`; ดูส่วนที่สิบในเอกสารเดียวกัน)

| Package | เนื้อหา | เขียนหรือห่อ |
|---|---|---|
| `std/crypto/tls` | client และ server, certificate, ALPN, เฉพาะ TLS 1.2 และ 1.3 | ห่อ OpenSSL หรือ BoringSSL |
| `std/crypto/rsa`, `ecdsa`, `ed25519`, `x509` | ลงลายเซ็นและตรวจ, อ่าน key และ certificate | ห่อไลบรารีเดียวกัน |
| `std/net/http` | HTTPS สำหรับ client และ server | เขียนบน `tls` |
| `jwt` | เพิ่ม RS256, ES256, EdDSA, JWKS | เขียนบนตัวข้างบน |
| `mysql` (repository ของตัวเอง) | protocol, `caching_sha2_password` และ `mysql_native_password`, prepared statement, TLS, pool | เขียน |
| `postgres` (repository ของตัวเอง) | protocol, SCRAM-SHA-256, prepared statement, TLS และ pool | เขียน |

ขนาด: ใหญ่ ประมาณ 8,000 บรรทัด ส่วนมากเป็น protocol ทั้งสอง

ถือว่าเสร็จเมื่อ: service ของหัวข้อที่ 2 รันกับ MySQL และกับ PostgreSQL ผ่าน TLS โดยมี pool และรอดจากการที่ฐานข้อมูลถูก restart ขณะรับ load

### M6 — HTTP/2

ต้องมี M4 เพราะ connection เดียวแบก request จำนวนมากพร้อมกัน และต้องมี M5 เพราะ browser พูด HTTP/2 ผ่าน TLS พร้อม ALPN เท่านั้น

- frame, HPACK, flow control ของ connection และของแต่ละ stream, ไม่สนใจ priority, `GOAWAY`, ขีดจำกัดป้องกันการ flood แบบที่รู้จักกัน (reset, settings, ping, continuation);
- ทำ server ก่อน แล้วจึง client; `h2c` สำหรับ traffic ที่อยู่หลัง proxy;
- handler ตัวเดียวกันให้บริการทั้ง HTTP/1.1 และ HTTP/2

เขียนหรือห่อ: ทางไหนก็ได้ การเขียนเองประมาณ 5,000 บรรทัด และมีเครื่องมือตรวจความสอดคล้องแบบสาธารณะ (`h2spec`) ให้ test เทียบ การห่อ `nghttp2` เร็วกว่าแต่เพิ่มไลบรารี C เข้าไปใน server ทุกตัว (เจ้าของเลือกแบบห่อ; เฉพาะโปรแกรมที่ import `std/net/http2` เท่านั้นที่ต้องใช้ไลบรารีนี้)

สร้างแล้ว ห้าขั้น เริ่มจาก server แบบไม่มี TLS และแบบมี TLS (`33-http2.md`) ซึ่งตอบ HTTP/1.1 บนพอร์ตเดียวกันด้วย และสิ่งที่ gRPC ต้องใช้จากมัน: body ที่ handler อ่านไปพร้อมกับที่มันเข้ามา และ header หลัง body ของคำตอบ ไลบรารี gRPC ของ Go ได้สิ่งที่มันคาดจาก `examples/http2/grpc.nx` จาก 146 กรณีของ `h2spec` บน TLS ผ่าน 144 หรือ 145 กรณี แล้วแต่ version ของ nghttp2 และน้อยลงหนึ่งกรณีเมื่อไม่มี TLS; เอกสารนั้นบอกว่าทำไมกรณีที่เหลือจึงไม่ผ่าน จากนั้นคือ client ที่ส่ง request ของ task หลายตัวบน connection เดียว และไลบรารี gRPC กับ `net/http` ของ Go ตอบมันเหมือนที่ตอบ client ของตัวเอง สุดท้ายคือการวัดเทียบกับ Go: server ตอบ request เล็กได้ 1.4 ถึง 8.3 เท่า และเมื่อใช้ task ตอบการเรียกและข้อความของ gRPC ได้ 0.9 ถึง 1.4 เท่าของไลบรารีของ Go ส่วน client เรียก gRPC ได้ 0.7 ถึง 0.9 เท่า

ถือว่าเสร็จเมื่อ: `h2spec` ผ่าน และ gRPC เป็นไปได้ (หัวข้อที่ 7)

### M7 — HTTP/3

HTTP/3 คือ HTTP บน QUIC: UDP, TLS 1.3 อยู่ภายใน transport, การกู้คืนจากการสูญหาย, การควบคุมความคับคั่ง (congestion control), การย้าย connection มันใหญ่กว่า HTTP/2 กับ TLS รวมกัน ตัว Go เองไม่มี HTTP/3 server ในไลบรารีมาตรฐาน

แผน: ห่อไลบรารี C (`ngtcp2` กับ `nghttp3`, หรือ `quiche`, หรือ `msquic`) หลัง M6 และทำก็ต่อเมื่อมีผู้ใช้ต้องการให้ process ของ NEXUS เป็นจุดสิ้นสุดของ QUIC เอง

### M8 ถึง M12 — เทียบกับ Erlang/Elixir

server บน BEAM อยู่รอดต่อความผิดพลาดของ request หนึ่งได้ ถือ connection จำนวนมหาศาลที่ทุกตัวมีส่วนร่วมได้ และมองเข้าไปดูได้ขณะที่มันรัน NEXUS ถือ connection ที่เงียบอยู่ได้โดยไม่ใช้ thread (`25-concurrency-threads.md` หัวข้อที่ 7) และมี compiler ป้องกัน data race ส่วนที่เหลือของรายการนั้นยังไม่มี milestone ห้าตัวนี้คือส่วนที่เหลือ มันต้องมี M4 และ M5 แต่ไม่ต้องมีทั้ง M6 และ M7 (ข้อความนี้เขียนก่อน M8 หลังจากนั้น M8 ถึง M11 และสามขั้นของ M12 สร้างแล้ว)

**ก่อนจะทำ มีค่า baseline** วัดเมื่อ 2026-12-27 ด้วย `benchmarks/beam.py`: server ของ HTTP benchmark ที่เขียนด้วย NEXUS, ตัวหนึ่งด้วย Elixir บน Bandit และตัวที่เขียนด้วย Rust และ Go บน Linux arm64 ใน Docker ที่มี 16 processor ตารางนี้คือการรันครั้งแรกจากสองครั้ง:

| Server | connection ที่เปิดค้างไว้ (request/s) | connection ใหม่ทุกครั้ง (request/s) | หน่วยความจำเมื่อมี connection ว่าง 10,000 เส้น (MB) | request/s เมื่อมีมันอยู่ด้วย |
|---|---:|---:|---:|---:|
| NEXUS | 158,179 | 54,239 | 49.1 | 158,333 |
| Elixir | 130,838 | 66,079 | 494.8 | 129,147 |
| Rust | 162,059 | 31,327 | 138.4 | 163,375 |
| Go | 87,701 | 58,445 | 209.0 | 100,481 |

NEXUS นำ Elixir ในเรื่อง connection ที่เปิดค้างไว้และเรื่องหน่วยความจำ และตามหลังในกรณีที่ทุก request มี connection ของตัวเอง อยู่ 18 ถึง 20% ในการรันสองครั้ง connection ใหม่ได้ turn แรกบน thread ที่เริ่มขึ้นมาเพื่อมัน (`std/net.nx`, `serve_turns`); ส่วนต่างนั้นมาจากตรงนี้มากแค่ไหนวัดพร้อมกับข้อแรกของ M11 ซึ่งหลังจากนั้นได้ลดส่วนต่างลงไปส่วนหนึ่งแล้ว load สร้างบนเครื่องเดียวกัน จึงแย่ง processor กับ server ที่ยังไม่ได้วัดในตอนนั้น: chat ซึ่ง NEXUS เขียนให้ดีไม่ได้ก่อนมี M9 (ห้องบน WebSocket วัดพร้อมกับ M10, `30-websocket-pubsub.md` หัวข้อที่ 10); x86-64; เวลา processor และ latency ตารางอยู่ใน `benchmarks/results/linux-arm64-docker/beam.md`

### M8 — ความผิดพลาดที่ไม่ทำให้โปรแกรมจบ

ก่อน M8 `assert` ที่ไม่ผ่าน หรือ index ที่เกินช่วง ใน task ใดก็ตามทำให้ทั้งโปรแกรมจบ และไม่มี destructor ตัวใดทำงาน request ที่ไม่ดีตัวเดียวทำให้ connection ทุกเส้นของ server ล้มไปด้วย นี่คือช่องว่างที่กว้างที่สุดในห้าข้อ

- ความผิดพลาดจบ task และสิ่งที่ task เป็นเจ้าของถูกคืน;
- สิ่งที่ task ซึ่ง fail ถือ lock ไว้จะถูกทำเครื่องหมาย เพื่อให้คนที่ lock ต่อรู้ว่าค่าอาจถูกแก้ไปครึ่งทาง;
- server ตอบ 500 แล้วทำงานต่อ ("การกู้คืนจาก handler ที่ fail" ที่ M2 เว้นไว้ และขีดจำกัดเวลาของ handler);
- supervisor: group ที่ได้รับแจ้งเมื่อ task ตัวหนึ่งของมัน fail และเริ่ม task นั้นใหม่ภายในขีดจำกัดจำนวนครั้ง

การจบ task จากภายนอกไม่อยู่ในรายการ BEAM ทำได้เพราะ process ไม่แชร์หน่วยความจำกันเลย; ที่นี่ task ที่ถูกจบจากภายนอกจะทิ้ง lock ที่ถือไว้ และค่าของมันจะไม่ถูกทำลาย task จึงถูกขอให้หยุดแทน (`25-concurrency-threads.md` หัวข้อที่ 6) เจ้าของยืนยันข้อนี้แล้ว (หัวข้อที่ 11)

งานนี้ต้องมีเอกสารออกแบบก่อน: มันเปลี่ยนสิ่งที่ compiler generate ให้ทุกเส้นทางที่ fail ได้ เอกสารนั้นคือ `26-failure-isolation.md`; แปดขั้นของมันสร้างแล้ว: ความผิดพลาดจะกลับไปยัง `task.attempt` หรือจบ task ของมัน, mutex ที่การเรียกซึ่ง fail ถือไว้ถูกทำเครื่องหมาย, HTTP server ตอบ 500 สำหรับ handler ที่ fail, `task.supervise` รัน task ที่ fail ใหม่, กำหนดขีดจำกัดเวลาให้ handler ได้ และสิ่งที่การรีวิวในขั้นที่ 8 พบถูกแก้แล้วหรือระบุไว้ในเอกสารนั้น ขนาด: ใหญ่

ถือว่าเสร็จเมื่อ: handler ที่ตั้งใจให้ fail ตอบ 500, request แบบนั้น 10,000 ครั้งไม่ทิ้งหน่วยความจำหรือ lock ค้างไว้เมื่อรันภายใต้ sanitizer และ request อื่นที่เข้ามาข้างๆ ได้รับคำตอบ

### M9 — connection ที่ task อื่นเขียนใส่ได้

ก่อน M9 connection ของ `serve_turns` ได้ turn เมื่อมี byte เข้ามา เมื่อมีที่ว่างให้เขียน หรือเมื่อถึงเวลาของมัน task อื่นไม่มีทางปลุกมันได้ server จึงส่งข้อมูลให้ client ที่เงียบอยู่ไม่ได้ เว้นแต่จะคอยดูตาม timer หรือเก็บ thread ของ connection นั้นไว้รอ channel (`net.serve`) ซึ่งเป็นสิ่งที่ `serve_turns` มีไว้เพื่อเลี่ยง

- handle ของ connection ที่ task ใดก็ได้ส่งข้อมูลใส่ได้ โดยมีขีดจำกัดของสิ่งที่รอส่ง;
- loop ตื่นขึ้นมาเพื่อมัน เหมือนที่ทำกับ socket;
- คำตอบที่ส่งเป็นส่วนๆ (อีกอย่างหนึ่งที่ M2 เว้นไว้; gzip ซึ่งเป็นอย่างสุดท้ายในนั้น มาหลัง M10) และ server-sent events บนมัน;
- ทำไปพร้อมกัน: `sync.when` และ `task.join` แบบที่บอกได้ว่าตัวเองถูกสั่งหยุด และ listener ที่สร้างจาก socket ที่โปรแกรมแม่ส่งต่อมาให้ เพื่อการ restart ที่ไม่ทำ connection หลุด (`25-concurrency-threads.md` หัวข้อที่ 10)

ขนาด: กลาง การออกแบบอยู่ใน `29-waiting-connections.md` พร้อมการตัดสินใจของเจ้าของเมื่อ 2026-12-28 สร้างแล้ว: mailbox ของ connection ใน `net.serve_turns` ที่ task ใดก็ได้ `post` ใส่ได้; คำตอบของ `std/net/http` ที่ส่งไปตามที่สร้างขึ้น รวมถึง server-sent events; การวัดด้านล่าง ได้ 16.4 ms จนถึง stream สุดท้ายจาก 10,000 stream เทียบกับ 16.9 ของ Elixir ใน Docker เดียวกัน (หัวข้อที่ 13 ของเอกสารนั้น); และ `sync.when` กับ `task.join_or_stopped` ที่บอกได้ว่าถูกสั่งหยุด พร้อม `net.inherited_listener` (หัวข้อที่ 14)

ถือว่าเสร็จเมื่อ: task หนึ่งส่งข้อความไปยัง connection ที่กำลังรอ 10,000 เส้น โดยไม่มี thread สำหรับแต่ละเส้น และเวลาจนถึงเส้นสุดท้ายได้รับถูกวัดเทียบกับ Elixir

### M10 — WebSocket และ publish กับ subscribe

| Package | เนื้อหา | เขียนหรือห่อ |
|---|---|---|
| `std/net/websocket` | handshake, frame, ping และ pong, การปิด, ขีดจำกัดขนาดข้อความ; บน `serve_turns` และผ่าน TLS | เขียน โดยสร้างบน `http`, `sha1`, `base64` |
| `pubsub` | topic ที่ connection subscribe, การส่งไปยัง topic และใครอยู่ในนั้นตอนนี้ (สิ่งที่ Phoenix เรียกว่า Channels และ Presence) | เขียน |

wire protocol ของ Socket.IO เป็น package แยกของตัวเองในหัวข้อที่ 7 สำหรับผู้ใช้ที่ client ของเขาพูด protocol นั้น

ขนาด: กลาง การออกแบบและสิ่งที่สร้างอยู่ใน `30-websocket-pubsub.md` ลงวันที่ 2026-12-28: `std/net/websocket`, `std/net/pubsub` (อยู่ใน `std` ไม่ใช่ package แยก) และ `examples/chat`; ค่าเริ่มต้นด้านความปลอดภัยอยู่ในหัวข้อที่ 6 ของเอกสารนั้น, Autobahn ในหัวข้อที่ 9 และการวัดเทียบกับ Elixir ในหัวข้อที่ 10 client เพิ่มเข้ามาหลังขั้นทั้งหมดในวันเดียวกัน (หัวข้อที่ 13 ในเอกสารนั้น)

ถือว่าเสร็จเมื่อ: chat server ผ่านชุด test ของ Autobahn และถือ client 10,000 รายในห้องต่างๆ โดยมีการส่งข้อความไปยังห้องตามแบบที่การวัดของ M9 มี

### M11 — task ที่มีต้นทุนต่ำ

ตอนที่วางแผนนี้ task คือ thread ของระบบที่จอง stack ไว้ 8 MB และทุก turn ของ `serve_turns` ที่มีงานใช้หนึ่งตัว ส่วน process ของ Erlang มีขนาดไม่กี่ kilobyte และ scheduler ของมันดึง processor คืนจากตัวที่รันนาน

- **อย่างแรก thread ที่เก็บไว้ใช้ซ้ำ** เสร็จเมื่อ 2026-12-27: thread ที่ทำ task เสร็จแล้วจะรอ task ถัดไปหนึ่งวินาที (`25-concurrency-threads.md` หัวข้อที่ 3) บน Linux ใน Docker การเริ่ม thread มีต้นทุน 18 microsecond และการปลุกหนึ่งตัวมีต้นทุน 10 ตอนนี้กรณี connection ของตัวเองต่อหนึ่ง request ตอบได้เร็วขึ้น 7.5% โดยใช้ processor น้อยลง 21% ซึ่งยังตามหลัง Elixir อยู่; ส่วนที่เหลือส่วนใหญ่คือการที่ระบบปลุก thread;
- **จากนั้น task ที่ไม่ใช่ thread**: task ที่ถูกวางพักตรงจุดที่มันรอแล้วหยิบขึ้นมาทำต่อ, worker thread พร้อม queue ของตัวเอง และ scheduler ที่ไม่มี task ไหนครองไว้ได้ตลอดไป เดิมคาดว่าข้อนี้จะเปลี่ยนวิธีที่ compiler สร้าง function ทุกตัวที่มีการรอ; การออกแบบให้แต่ละ task มี stack ของตัวเอง จึงไม่ต้องเปลี่ยน ส่วนคำถามว่าโค้ด C แบบ `extern` ที่ block ทำอะไรกับ worker ยังอยู่;
- mailbox ของ task หรือ actor (`05-concurrency.md` หัวข้อที่ 5) ถ้าปรากฏว่า channel ไม่พอ;
- ทำควบคู่กัน จาก `25-concurrency-threads.md` หัวข้อที่ 10: การยืมที่ task ใดก็ได้ของ group ถือไว้ และ closure

ขนาด: ส่วน pool เล็ก ส่วนที่เหลือเป็นรายการที่ใหญ่ที่สุดของแผนนี้รองจาก M7 อาจล้มเหลว และต้องมีเอกสารออกแบบกับเกณฑ์หยุดโครงการของตัวเอง

การออกแบบคือ `31-light-tasks.md` ลงวันที่ 2026-12-28 พร้อมผลวัดจากตัวต้นแบบและเกณฑ์หยุดโครงการ สร้างแล้วทั้งสี่ขั้น (2026-12-28 ถึง 30) เกณฑ์หยุดโครงการวัดหลังขั้นที่สามและผ่าน (หัวข้อที่ 8 ในเอกสารนั้น) และขั้นที่สี่ซึ่งเจ้าของสั่งให้ทำ ทำให้ task เป็นค่าเริ่มต้น

ถือว่าเสร็จเมื่อ: task 100,000 ตัวที่แต่ละตัวรอ connection รันอยู่ในโปรแกรมเดียว และตัวที่คำนวณโดยไม่มีการรอไม่ทำให้ตัวอื่นหยุด

### M12 — การรันระบบ และหลายเครื่อง

- การมองเข้าไปในโปรแกรมที่กำลังรัน: task ต่างๆ, แต่ละตัวรออะไร, queue ยาวแค่ไหน, หน่วยความจำ โดยถามผ่าน socket (คือ `observer` ของ Erlang) สร้างแล้ว: `std/inspect`;
- การ trace request หนึ่งตัวผ่าน task ที่มันผ่าน และต่อไปยังโปรแกรมอื่น สร้างแล้ว: `std/trace` พร้อม OTLP ใน `std/trace/otlp`;
- เปลี่ยน server เป็น version ใหม่โดยไม่มี connection หลุด BEAM แทนที่โค้ดในโปรแกรมที่กำลังรัน; ส่วน NEXUS ซึ่ง compile ล่วงหน้า จะเริ่มโปรแกรมใหม่ ส่ง listener ให้ (M9) แล้วปล่อยให้ตัวเก่าจัดการ connection ของมันให้เสร็จ ไม่มีแผนแทนที่โค้ดในตัวโปรแกรมที่รันอยู่ สร้างแล้ว: `std/service`;
- หลายเครื่อง: การเป็นสมาชิก (membership), การส่งข้อความระหว่างเครื่อง และ publish กับ subscribe ข้ามเครื่อง `08-distributed-systems.md` จัดเรื่องนี้ไว้หลัง 1.0 และแผนนี้ไม่ได้เลื่อนมัน

ขนาด: สามข้อแรกขนาดกลาง; หลายเครื่องขนาดใหญ่ สิ่งที่สร้างแล้ว และสิ่งที่หลายเครื่องจะต้องใช้ อยู่ใน `34-running-it.md`

ถือว่าเสร็จเมื่อ: server ถูกเปลี่ยนขณะรับ load โดยไม่มี request ใด fail และการมองเข้าไปในนั้นแสดงได้ว่า request ที่ช้ากำลังรอ task ไหน ทำได้แล้วทั้งสองอย่าง: `scripts/test-replace.py` เปลี่ยน server ขณะรับ load และ `std/inspect` คือการมองนั้น

### สิ่งที่ใช้ได้กับทั้งสาม version ก่อน M5

คือ reverse proxy ด้านหน้า Caddy, nginx หรือ cloud load balancer พูด TLS, HTTP/2 และ HTTP/3 กับ client และพูด HTTP/1.1 กับ service บนเครื่องเดียวกัน `deploy/Caddyfile` ทำแบบนี้ให้ `nexus serve` service ส่วนใหญ่ใน production ไม่ว่าภาษาใดก็รันแบบนี้ ดังนั้นหลัง M2 ก็เข้าถึง service ของ NEXUS ได้ผ่านทั้งสาม version แล้ว และ M6 กับ M7 คือเรื่องการจบ protocol เหล่านั้นในตัว process เอง ตั้งแต่ M5 process จบ TLS เองได้ด้วย `std/net/https`; ส่วน HTTP/2 ไปยัง browser และ HTTP/3 ยังเป็นหน้าที่ของ proxy

## 6. ลำดับ และอะไรขึ้นกับอะไร

@@code@@

M1 ถึง M3 ไม่ต้องตัดสินอะไรเพิ่มจากหัวข้อที่ 4 ตั้งแต่ M4 เป็นต้นไป milestone ทุกตัวในแผนภาพต้องมีตัวก่อนหน้า

M8 ถึง M12 แตกกิ่งออกหลัง M5 และเดินคู่ขนานกับ M6 และ M7:

@@code@@

ลำดับซึ่งเจ้าของยืนยันให้ M8 ถึง M10 มาก่อน M6 และ M7 คือ M8, M9, M10 แล้วจึง M11 และ M12 ท้ายสุด pool ของ thread ตอนต้นของ M11 ไม่ต้องพึ่งตัวอื่นเลย จะหยิบมาทำเมื่อไรก็ได้ที่การวัดเรียกร้อง M12 ยังต้องมี M9 สำหรับ listener ที่ส่งต่อ และข้อสุดท้ายของมันต้องมี M10

เจ้าของตัดสินเมื่อ 2026-12-27 ว่าให้สร้าง milestone ก่อน แล้วค่อยปรับจูนความเร็วเพื่อแข่งกับตัวอื่นทีหลัง แต่ละขั้นยังถูกวัดเทียบกับเกณฑ์ของมัน และสิ่งที่มาปรับจูนเติมทีหลังไม่ได้ อย่างเช่น task ของ M11 ต้องออกแบบเพื่อความเร็วตั้งแต่ต้น

## 7. Package หลังจากถึงเป้าหมาย

อยู่ใน repository ของตัวเอง เรียงคร่าวๆ ตามลำดับที่ service ต่างๆ เรียกหา:

| Package | ต้องมี | เขียนหรือห่อ |
|---|---|---|
| `uuid` (v4, v7) | `crypto/rand` | เขียน |
| `bcrypt`, `argon2` | — | ห่อ |
| config: flag, TOML, YAML ส่วน environment และไฟล์ `.env` อยู่ใน `std/os` ตั้งแต่ M2 | `os` | เขียน |
| `validate` สำหรับ body ของ request | `json` | เขียน |
| `compress/gzip` (ตั้งแต่ 2026-12-28 คือ `std/compress/gzip`), `zstd` | — | ห่อ zlib, zstd |
| `redis` (ตั้งแต่ 2026-12-27 คือ `std/database/redis`) | `net`, M4 สำหรับ pool | เขียน |
| `migrate` สำหรับ schema ของฐานข้อมูล | `database/sql` | เขียน |
| `socketio` (ฝั่ง server ของ Socket.IO) | `websocket` (M10) | เขียน |
| `html/template`, `text/template` | — | เขียน |
| metrics (ข้อความแบบ Prometheus); tracing (OpenTelemetry ผ่าน HTTP) คือ `std/trace` ตั้งแต่ 2026-12-30 | `http` | เขียน |
| `smtp` | `net`, `tls` | เขียน |
| `oauth2`, OpenID Connect client | `http` client, `jwt` | เขียน |
| `s3` และ HTTP API แบบลงลายเซ็นอื่นๆ (ตั้งแต่ 2026-12-27 ของ AWS คือ `std/aws`) | `http` client, `hmac` | เขียน |
| `protobuf` แล้วจึง `grpc` | M6 | เขียน |
| `mongodb`, `kafka`, `nats`, `amqp` | `net`, `tls`, M4 | เขียน |
| `csv`, `xml`, `msgpack` | — | เขียน |
| `cron`, rate limiter, การ retry แบบ backoff | `time`, M4 | เขียน |

## 8. กฎสำหรับทุก package

- test เทียบกับค่าที่เผยแพร่แล้วหรือ implementation อื่นในที่ที่มี: ค่า hash vector, ตัวอย่างใน RFC, `h2spec`, token และ traffic ของฐานข้อมูลจาก reference implementation
- โปรแกรม test ทุกตัวรันภายใต้การตรวจ leak ซึ่งชุด test ตั้งให้ และภายใต้ address sanitizer กับ thread sanitizer โดยสั่งเอง (`NEXUS_CLANG_FLAGS`) ก่อนจะเรียกว่าขั้นนั้นเสร็จ ส่วน undefined-behavior sanitizer ตรวจเฉพาะโค้ด C
- ทุกอย่างที่อ่าน byte จากภายนอก (JSON, HTTP, protocol ของฐานข้อมูล, JWT) มีขีดจำกัดของขนาดและความลึก และถูกรันกับ input ที่ผิดรูปแบบ และกับ fuzzer ของ `fuzz/` (`scripts/fuzz.sh`)
- `unsafe` มีได้เฉพาะในไฟล์ที่ต่อกับ C `nexus get` แสดงให้ผู้ใช้เห็นว่าเหลืออะไรอยู่
- ค่าลับถูกเปรียบเทียบแบบใช้เวลาคงที่ และไม่ถูกเขียนลง log
- version คือ tag `vX.Y.Z` ก่อน `v1.0.0` interface อาจเปลี่ยนได้; หลังจากนั้นจะไม่เปลี่ยนถ้าไม่ขึ้น major version ใหม่
- มี documentation comment บนทุกอย่างที่เป็น `pub` เพื่อให้ `nexus doc` และ `nexus serve` มีอะไรแสดง

## 9. สิ่งที่เครื่องมือต้องมีระหว่างทาง

- `nexus get` กับ host จริง และ `nexus serve` บนเครื่องจริง (`deploy/README.md`): ภายใน M1 อย่างแรกทำแล้วเมื่อ 2026-12-28 ส่วน `nexus serve` ยังไม่ได้รันบนเครื่องสาธารณะ
- ตรวจ checksum ตอน build ไม่ใช่แค่ตอน fetch; การเลือก version เมื่อ package สองตัวต้องการคนละ version: ภายใน M3 ซึ่งเป็นตอนที่โปรแกรมมี package มากกว่าไม่กี่ตัว ยังไม่เสร็จ แม้หลัง M5 แล้ว
- formatter และ language server (Phase 5): ต้องมีก่อนจะขอให้คนอื่นเขียน package
- fuzzer และวิธีรัน test ของ package ภายใต้ sanitizer ด้วยคำสั่งเดียว: ภายใน M2 ทั้งสองอย่างมาหลัง M5: `scripts/fuzz.sh` และ `NEXUS_CLANG_FLAGS=-fsanitize=address nexus test`
- platform ที่มากขึ้น Linux arm64 คือที่ที่ service ส่วนใหญ่กำลังมุ่งไป และ Windows ยังไม่รองรับเลย

## 10. ขนาดของงาน พูดกันตรงๆ

M0 ถึง M3 เป็นงานสำหรับคนเดียว: ระดับ 10,000 บรรทัดของ NEXUS ส่วนใหญ่เป็น test M4 เป็นการออกแบบส่วนหนึ่งของภาษาใหม่และมีโอกาสล้มเหลวได้; M8 และ M11 คืองานประเภทนั้นตัวถัดไป M5 ถึง M12 และหัวข้อที่ 7 คือสิ่งที่ `16-roadmap-and-team.md` เรียกว่างานหลายปีด้วยทีมเล็ก และเป็นสิ่งที่ในภาษาอื่นทุกภาษาชุมชนช่วยกันเขียนมาตลอดหลายปี (ในจำนวนนี้ M5, M6 และ M8 ถึง M11 สร้างแล้วหลังจากนั้น) ภาษาจะถูกใช้ใน production ก็ต่อเมื่อคนอื่นเขียน package ให้มัน แผนหลัง M3 จึงเป็นเรื่องของคนมากพอๆ กับเรื่องโค้ด: บทสอน, เว็บไซต์ของ package และผู้ใช้คนแรกที่มี service จริง

## 11. คำถามที่รอเจ้าของตอบ

1. service ของหัวข้อที่ 2 เป็นเป้าหมายที่ถูกต้องหรือไม่ หรือมี service จริงรออยู่ซึ่งควรเป็นเป้าหมายแทน?
2. `std` ส่งมาพร้อม compiler และ driver อยู่ข้างนอก: ยอมรับหรือไม่?
3. OpenSSL หรือ BoringSSL สำหรับ TLS? M5 เลือก OpenSSL 3.0 หรือใหม่กว่า ซึ่งระบบต่างๆ มีอยู่แล้ว; เจ้าของยังไม่ได้ยืนยัน
4. ตอบแล้ว: เจ้าของเลือกห่อ `nghttp2`
5. ตอบแล้ว: M4 ไม่ได้รอให้นักพัฒนา Go ลองบทสอน; เจ้าของเป็นคนสั่ง ที่ยังค้างคือจะให้พวกเขาลองก่อนที่จะสร้างอะไรต่อบนกฎการยืมหรือไม่
6. ตอบแล้วเมื่อ 2026-12-27: M8 ถึง M10 มาก่อน M6 และ M7 proxy พูด HTTP/2 และ HTTP/3 ให้อยู่แล้ว (หัวข้อที่ 5); แต่ไม่มีอะไรที่อยู่หน้า server ให้ M8 ถึง M10 แก่มันได้
7. ตอบแล้วเมื่อ 2026-12-27: task ถูกขอให้หยุดเท่านั้น M8 ไม่จบ task จากภายนอก
