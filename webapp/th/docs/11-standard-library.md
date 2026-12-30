<!-- source: 60b5fdc4eb1a9e12 -->
# 11 — ไลบรารีมาตรฐาน

**สถานะ:** ข้อเสนอเรื่อง module ต่างๆ หลายส่วนสร้างแล้วใน `std/` ตามที่หัวข้อที่ 2 ระบุ บันทึกตามที่สร้างจริงคือ `std/README.md`

## 1. นโยบายของไลบรารีมาตรฐาน

รักษาไลบรารีแกนกลางให้เสถียร ใช้ข้าม platform ได้ และผ่านการ test อย่างดี การเชื่อมต่อที่เปลี่ยนเร็วหรือผูกกับผู้ผลิตรายใดรายหนึ่งควรอยู่ใน package ที่กำหนดเวอร์ชันแยกต่างหาก milestone แรกๆ สร้างเพียง subset เล็กๆ ของ `core`, `collections`, `string` และ `io` ดู `20-v0.1-scope.md`

## 2. Module ที่เสนอ

- `core`: ชนิดพื้นฐาน, หน่วยความจำ, panic, intrinsic
- `collections`: list, map, set, deque และ heap
- `string`: Unicode และการประมวลผลข้อความ
- `math`: scalar, vector, matrix, quaternion
- `time`: นาฬิกา, ช่วงเวลา, timer
- `io` และ `fs`: stream และระบบไฟล์
- `net`: TCP, UDP, socket
- `http`: client/server ของ HTTP
- `async`: task, scope, การยกเลิก
- `sync`: lock, atomic, channel
- `actor`: primitive ของ actor ในเครื่อง
- `crypto`: interface ด้าน cryptography ที่ผ่านการตรวจสอบแล้ว
- `encoding`: การเข้ารหัสแบบ JSON, binary และข้อความ
- `process`: API ด้าน process และ environment
- `testing`: assertion, fixture, property test
- `reflect`: runtime metadata แบบจำกัด
- `gpu`: abstraction ของ GPU แบบเลือกใช้ได้ (หลัง 1.0)
- `game`: module ของ game runtime แบบเลือกใช้ได้ (หลัง 1.0)

ที่สร้างแล้วจนถึงตอนนี้ใน `std/` ของ repository นี้ โดยมี `std/README.md` เป็นคู่มือพร้อมตัวอย่างของแต่ละตัว:

| ที่เสนอ | สร้างออกมาเป็น |
|---|---|
| `collections` | `std/collections/map` ส่วน list และ arena อยู่ในตัว compiler |
| `time` | `std/time`: นาฬิกาสองแบบ, `sleep`, ช่วงเวลา, วันที่, วันที่แบบ RFC 3339 และแบบ HTTP ไม่มี timer |
| `io` และ `fs` | `std/io`, `std/fs`: ไฟล์, ไดเรกทอรี |
| `net` | `std/net`: TCP, UDP, การค้นหาชื่อ, การจำกัดเวลา และ mailbox สำหรับส่งข้อความไปหา connection ที่รออยู่ |
| `async` | `std/task`: thread ที่ group เป็นเจ้าของ ซึ่ง group จะรอและสั่งให้หยุดได้, ผลลัพธ์ที่ join ได้, map แบบขนาน, การให้หลาย thread ยืม list และการรัน task ที่ fail ใหม่ ไม่มี `async` และไม่มี task ที่ไม่ใช่ thread |
| `sync` | `std/sync`: mutex ที่เป็นเจ้าของค่าของมัน, ตัวเลขแบบ atomic, channel |
| `http` | `std/net/http` พร้อม router และ client, `std/net/http/middleware` และ `std/net/https` สำหรับ TLS, การตอบเป็นส่วนๆ และ server-sent events, `std/net/websocket` และ `std/net/pubsub` รองรับ HTTP/1.1 เท่านั้น และไม่มี WebSocket client |
| `crypto` | `std/crypto/sha1`, `sha256`, `sha512`, `sha3`, `hmac`, `pbkdf2`, `rand`, `mldsa` และส่วนที่อยู่บน OpenSSL คือ `tls`, `pkey`, `rsa`, `ecdsa`, `ed25519`, `x509` |
| `encoding` | `std/encoding/hex`, `base64`, `json` |
| `process` | `std/os`: argument, environment, ไฟล์ `.env`, การจบโปรแกรม ไม่มี child process |
| `testing` | `nexus test` รัน `fn test_...` ยังไม่มี module ของ assertion |
| ไม่อยู่ในรายการ | `std/log`, `std/database/sql` คือ interface ของฐานข้อมูล SQL พร้อม driver สำหรับ SQLite และ PostgreSQL ใน `packages/`, `std/database/mysql`, `std/database/redis` และ `std/aws`; `std/inspect`, `std/trace` และ `std/service` |

ยังไม่เริ่ม: `string` ส่วนที่นอกเหนือจากที่ compiler มี, `math`, `actor`, `reflect`

## 3. Module ที่อ่อนไหวด้านความมั่นคงปลอดภัย

cryptography ช่วงแรกควรใช้ implementation ที่ผ่านการ review แล้ว หรือ binding ไปยังไลบรารีที่เป็นที่ยอมรับ อย่าคิดค้น algorithm ด้าน cryptography ขึ้นเอง การออกแบบ API ควรทำให้ค่าเริ่มต้นที่ปลอดภัยใช้ง่าย และทำให้ทางเลือกที่ไม่ปลอดภัยต้องเขียนออกมาให้เห็นชัด

สถานะของโค้ดเมื่อเทียบกับข้อนี้: hash, HMAC, PBKDF2 และ ML-DSA ใน `std/crypto` เขียนด้วย NEXUS และตรวจเทียบกับค่าที่มีการเผยแพร่และกับ OpenSSL ทั้งหมดเป็น algorithm มาตรฐาน ไม่ใช่ของใหม่ แต่ไม่ใช่ implementation ที่ผ่านการ review และการ sign ของ ML-DSA ยังไม่ได้ตรวจเรื่องเวลาที่ใช้ซึ่งขึ้นกับ key ส่วน TLS, RSA, ECDSA, Ed25519 และ certificate เป็นของ OpenSSL byte สุ่มมาจากระบบปฏิบัติการ
