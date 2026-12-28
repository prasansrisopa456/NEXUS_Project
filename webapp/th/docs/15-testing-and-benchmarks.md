<!-- source: 3361d4b1e2878799 -->
# 15 — กลยุทธ์การ test และ benchmark

> เอกสารนี้คือกลยุทธ์ สิ่งที่วัดแล้วคือโปรแกรมหกตัว, HTTP server, service หนึ่งตัว และเวลาที่ใช้ compile เทียบกับ Rust และ Go และเทียบกับ Elixir บน Linux ในเรื่อง HTTP server, การส่งข้อความหนึ่งข้อความไปหา client ที่รออยู่ 10,000 ราย และห้อง WebSocket (`benchmarks/` โดยผลอยู่ใน `benchmarks/results/`) ไม่มี benchmark ใดในนั้นเทียบกับ C fuzzer ครอบคลุมตัวอ่าน byte จากภายนอก ไม่ได้ครอบคลุม compiler ส่วน WebSocket ไม่มี fuzz target และตรวจด้วย Autobahn โดยรันเอง (`30-websocket-pubsub.md` หัวข้อที่ 9)

## 1. ชั้นของการ test

- unit test ของ lexer และ parser
- test ของ AST และ semantic
- test ระบบชนิดข้อมูลทั้งแบบที่ต้องผ่านและต้องไม่ผ่าน
- test ของ IR verifier
- test ความถูกต้องของ optimizer
- test ความสอดคล้องของการสร้างโค้ด
- test ของ runtime และหน่วยความจำ
- stress test ด้านการทำงานพร้อมกัน
- integration test ของ FFI
- CI ข้าม platform
- fuzzing และ property-based test
- application ตัวอย่างแบบ end-to-end

## 2. ภาษาที่ใช้เทียบ benchmark

เทียบกับ Rust และ Go สำหรับงานด้านแกนของภาษา หน่วยความจำ และ server, เพิ่ม Elixir สำหรับงานด้าน actor และ supervision, เพิ่ม C หรือ C++ สำหรับงานด้าน frame ของเกมและ GPU เมื่องานเหล่านั้นมีแล้ว ใช้ algorithm ที่เทียบเท่ากันและบันทึกการตั้งค่าอย่างละเอียด รวมไลบรารีที่เป็นที่ยอมรับเมื่อเกี่ยวข้อง และเปิดเผยเมื่อการเปรียบเทียบไม่ได้อยู่บนเงื่อนไขเดียวกันจริง

## 3. Workload

- งานคำนวณบน CPU และงานที่มี branch มาก
- การ parse JSON และ binary
- throughput และ latency ของ HTTP
- workload ของ client ฐานข้อมูล
- การประมวลผลไฟล์
- การจัดตาราง task
- การส่งข้อความของ actor
- การจองหน่วยความจำและการถือครองไว้
- เวลาต่อ frame ของเกมและ simulation (หลัง 1.0)
- throughput ของ GPU kernel (หลัง 1.0)
- การส่งข้อความแบบ distributed (หลัง 1.0)

## 4. Metrics

- เวลาที่ใช้ compile
- ขนาดของไฟล์ executable
- throughput
- latency ที่ p50/p95/p99
- peak RSS
- จำนวนการจองหน่วยความจำต่อ operation
- การใช้ CPU
- overhead ของการจัดตาราง task
- เวลาต่อ frame และความแปรปรวนของมัน (หลัง 1.0)
- การใช้ GPU และ overhead ของการถ่ายโอนข้อมูล (หลัง 1.0)
- พลังงานต่อ operation ที่เสร็จสมบูรณ์ ในที่ที่วัดได้

## 5. กฎเพื่อความเป็นธรรม

ตรึงเวอร์ชันของ compiler, การตั้งค่า runtime, hardware, ระบบปฏิบัติการ, ขนาดของ workload, การ warm-up, จำนวนรอบที่ทำซ้ำ และวิธีทางสถิติ เผยแพร่ source code และผลดิบ ไม่ใช้ microbenchmark ตัวเดียวเป็นหลักฐานว่าเหนือกว่าโดยทั่วไปเป็นอันขาด

## 6. ด่านตรวจก่อน release

release candidate ต้องผ่านชุด test ด้านความถูกต้อง ความปลอดภัยด้านหน่วยความจำ การทำงานพร้อมกัน fuzz, platform และ regression ส่วนประสิทธิภาพที่ถดถอยต้องมีงบที่กำหนดไว้และข้อยกเว้นที่บันทึกเป็นเอกสาร
