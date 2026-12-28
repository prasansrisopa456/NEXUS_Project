<!-- source: 35f669967644c54b -->
# 14 — ความมั่นคงปลอดภัยและความเชื่อถือได้

> เอกสารนี้คือเป้าที่จะไปให้ถึง ที่สร้างแล้ว: block `unsafe`, SHA-256 ของ package แต่ละเวอร์ชันใน `nexus.sum`, รายงานเรื่อง `unsafe` และโค้ด C จาก `nexus get`, ขีดจำกัดใน parser และ HTTP server, TLS บน OpenSSL, fuzzer, `panic` ใน task ที่จบเฉพาะ task ไม่ใช่ทั้งโปรแกรม และ stack probe เพื่อให้ task ที่ใช้ stack จนหมดทำให้โปรแกรมหยุด แทนที่จะเขียนลงใน stack ของ task อื่น `task.supervise` รัน task ที่ fail ใหม่ ที่ยังไม่ได้สร้าง: signature ของ package และการ audit dependency บันทึกตามที่สร้างจริงคือ `26-failure-isolation.md` สำหรับเรื่องความผิดพลาด และ `30-websocket-pubsub.md` หัวข้อที่ 6 สำหรับค่าเริ่มต้นของ WebSocket

## 1. Threat model

สิ่งที่ต้องพิจารณา:
- dependency ที่เป็น package มุ่งร้าย
- plugin และ script ที่ไม่น่าไว้วางใจ
- FFI ที่ unsafe
- ข้อความจาก network ที่ผิดรูปแบบ
- ช่องโหว่ของ compiler และ parser
- การใช้ทรัพยากรจนหมด
- supply chain ที่ถูกเจาะ
- memory corruption ในไลบรารี native

## 2. มาตรการควบคุมด้านความมั่นคงปลอดภัย

- subset ของภาษาที่ปลอดภัยเป็นค่าเริ่มต้น
- block unsafe ที่ต้องเขียนอย่างชัดเจน
- checksum และ signature ของ package
- การ audit dependency
- build script ที่รันใน sandbox
- คิวของ task และ mailbox ที่มีขีดจำกัด
- การยืนยันตัวตนและการเข้ารหัสบน network
- ขีดจำกัดของ parser และ serializer
- quota ของทรัพยากร
- แนวทางการจัดการ secret
- release build ที่ทำซ้ำได้ผลเดิม

## 3. ความเชื่อถือได้

- การปิดระบบอย่างเรียบร้อย
- การยกเลิกแบบมีโครงสร้าง
- health check
- การแยกขอบเขตของความผิดพลาด
- ข้อมูลวินิจฉัยเมื่อ crash
- metrics ของ runtime
- test แบบ deterministic ในที่ที่ทำได้
- นโยบายเรื่องความเข้ากันได้และการ rollback

## 4. Cryptography

ใช้ไลบรารีและมาตรฐานด้าน cryptography ที่เป็นที่ยอมรับและผ่านการ review แล้ว โปรเจกต์ภาษานี้ไม่ควรออกแบบ algorithm การเข้ารหัสของตัวเอง
