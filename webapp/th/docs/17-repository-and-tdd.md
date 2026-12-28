<!-- source: ce979165a04633c9 -->
# 17 — โครงสร้าง repository และ TDD

**สถานะ:** โครงสร้างและวิธีทำงานที่เป็นเป้าหมาย ข้อความใต้ผังในหัวข้อที่ 1 และย่อหน้าสุดท้ายของหัวข้อที่ 4 บอกสิ่งที่มีอยู่ในปัจจุบัน

## 1. Monorepo ที่เสนอ

@@code@@

นี่คือโครงสร้างเป้าหมาย repository ในปัจจุบันเป็น Rust workspace ที่มี crate เดียวคือ `compiler/` ซึ่งส่วนต่างๆ ของมันคือไฟล์ใน `compiler/src`: `lexer`, `parser`, `ast`, `check` (ชื่อและชนิดข้อมูล), `lower` และ `nir` (IR), `verify`, `own` และ `borrow` (ความเป็นเจ้าของ), `llvm` และ `cshim` (โค้ด), `package`, `fetch`, `doc` และ `serve` (package), `main`, `lib` และ `diag` (คำสั่งและข้อความของมัน) และ `runtime.c` ข้างๆ กันมี `std/` และ `packages/` ที่เขียนด้วย NEXUS, `tests/`, `fuzz/`, `examples/`, `tutorial/`, `benchmarks/`, `scripts/`, `deploy/`, `diagrams/`, `assets/`, `webapp/` (เว็บไซต์) และ `docs/` ส่วน `effects/`, `tools/` และ `profiles/` ไม่มี profile `ai`, `game`, `distributed` และ `embedded` อยู่หลัง 1.0

## 2. วงรอบ test-driven development

สำหรับความสามารถของภาษาทุกอย่าง:
1. เขียนข้อเสนอของความสามารถและกฎทาง semantic
2. เพิ่ม compile test ทั้งแบบที่ต้องผ่านและต้องไม่ผ่าน
3. นิยามข้อความวินิจฉัย
4. สร้างการรองรับใน parser และ semantic
5. เพิ่มการแทนใน IR และกฎของ verifier
6. สร้างการรองรับในการสร้างโค้ดและ runtime
7. เพิ่มความครอบคลุมด้าน regression, fuzz และ benchmark
8. อัปเดตเอกสารอ้างอิงของภาษาและบันทึกการย้ายโค้ด

## 3. แม่แบบเกณฑ์รับความสามารถใหม่

- ปัญหาของผู้ใช้:
- syntax ที่เสนอ:
- semantic ที่เป็นทางการ:
- ผลต่อระบบชนิดข้อมูล:
- ผลต่อความปลอดภัยด้านหน่วยความจำ:
- ผลต่อการทำงานพร้อมกัน:
- การเปลี่ยนแปลงใน IR:
- การเปลี่ยนแปลงใน runtime:
- ข้อความวินิจฉัย:
- test:
- งบด้านประสิทธิภาพ:
- การ review ด้านความมั่นคงปลอดภัย:
- ผลต่อความเข้ากันได้ย้อนหลัง:

## 4. ด่านของ CI

pull request ทุกอันควรรัน formatting, linting, unit test, test ความสอดคล้องของ compiler, การตรวจ IR, test ของ runtime และ benchmark smoke suite ชุดตัวแทน ส่วน CI รายคืนควรรัน fuzzing, stress test และ platform หลากหลายกว่า

ปัจจุบันการ push ขึ้น `master` และ pull request ทุกอันรัน `cargo test` บน macOS Apple Silicon และ Linux x86-64 และบน Linux ยังรัน fuzzer เป้าละ 20 วินาที, test ของ `std/aws` กับตัวจำลอง และ test กับ PostgreSQL, MySQL และ Redis ด้วย ยังไม่มี formatting, linting, benchmark, การรันรายคืน, test WebSocket ด้วย Autobahn และการตรวจเว็บไซต์ ส่วน benchmark ต้องสั่งรันเอง
