<!-- source: c13795227c07915d -->
# 06 — Compiler และ Intermediate Representation

> เอกสารนี้คือข้อเสนอ ที่สร้างแล้ว: pipeline ของหัวข้อที่ 2 โดยยังไม่มีการตรวจ effect ไม่มี optimization pass ของตัวเอง และไม่มี debug metadata, มี IR ระดับเดียว (NIR) และใช้ LLVM เป็น backend บันทึกตามที่สร้างจริงคือ `20-v0.1-scope.md` สิ่งที่สร้างแล้วและสิ่งที่จะมาต่อไปอยู่ใน `24-production-plan.md` หัวข้อ "Where it stands"

## 1. สิ่งที่ compiler เป็นเจ้าของเอง

NEXUS เป็นเจ้าของ lexer, parser, semantic analysis, type checker, safety analysis, IR และนโยบาย optimization ของตัวเอง อาจใช้ backend อย่าง LLVM เพื่อออก machine code แต่มันไม่ใช่ตัวกำหนดความหมายของภาษา NEXUS

## 2. Pipeline

1. โหลด source และกราฟของ module
2. lexing
3. parse เป็น AST
4. resolve ชื่อและการมองเห็น (name and visibility resolution)
5. ตรวจชนิดข้อมูลและ effect
6. lowering เป็น NEXUS IR ที่มีชนิดกำกับ
7. วิเคราะห์ความเป็นเจ้าของและความปลอดภัยบน IR (ที่สร้างแล้ว: `own.rs` สำหรับการย้าย, `borrow.rs` สำหรับการยืมที่การเรียก return มา ดู ADR-004)
8. optimization pass
9. lowering เป็น IR ของเป้าหมายหรือของ backend
10. สร้างโค้ด, link และ debug metadata

## 3. ข้อกำหนดของ NEXUS IR

IR ที่สร้างเองควรแสดงสิ่งเหล่านี้ได้:
- ค่าที่มีชนิดกำกับและ control flow
- การทำงานกับหน่วยความจำและการโอนความเป็นเจ้าของที่ระบุชัด
- การเรียกฟังก์ชันและ closure
- การสร้าง task, await, การยกเลิก และ join
- การส่งและรับข้อความของ actor
- ข้อมูล effect และ capability
- ตำแหน่งใน source และ debug scope
- operation ที่ไม่ขึ้นกับเป้าหมาย

อย่าเข้ารหัสแนวคิดระดับสูงทุกอย่างลงใน IR ก้อนเดียวอย่างถาวร ให้ใช้ขั้นของ lowering ที่นิยามไว้ชัดเจนและ invariant ของ IR ที่ตรวจสอบได้

compiler ของ v0.1 สร้างระดับแรกของการออกแบบนี้ในชื่อ NIR: แต่ละฟังก์ชันคือ control-flow graph ของ basic block บนตัวแปร local ที่มีชนิดกำกับ expression ถูกแตกให้แบนเป็นการกำหนดค่าให้ที่ต่างๆ และมี verifier ตรวจทุกฟังก์ชันก่อนสร้างโค้ด `nexus emit-ir` พิมพ์มันออกมาให้ดู ตั้งแต่ v0.2 มันแสดงความเป็นเจ้าของได้ด้วย: ค่าที่เป็นเจ้าของหน่วยความจำถูกใช้ด้วย `move` และ `drop` บอกจุดที่ค่านั้นสิ้นสุด task และ effect ไม่ได้แสดงอยู่ใน IR โดย task คือการเรียกเข้าไปในไลบรารี

## 4. Optimization

pass ที่วางแผนไว้ (v0.1–v0.3 พึ่ง optimizer ของ LLVM ส่วน pass ระดับ NEXUS จะเพิ่มเมื่อผลการวัดบอกว่าคุ้ม):
- constant folding
- dead-code elimination
- common subexpression elimination
- inlining ที่ควบคุมขนาดได้
- escape analysis และการวิเคราะห์การจองหน่วยความจำ
- การแปลง loop
- การตัด bounds check ออกเมื่อพิสูจน์แล้วว่าปลอดภัย
- vectorization
- link-time optimization
- profile-guided optimization

## 5. Backend

เริ่มจาก native backend ตัวเดียวที่เชื่อถือได้ เพิ่มเป้าหมายใหม่เมื่อ ABI, การ debug, runtime และ CI พร้อมแล้วเท่านั้น LLVM เป็น backend ที่ใช้เริ่มต้นได้จริง ส่วนการทำ backend เองเป็นทางเลือกเชิงกลยุทธ์ในภายหลัง ไม่ใช่เงื่อนไขก่อนที่ภาษาจะใช้ประโยชน์ได้ compiler ตัว bootstrap เขียนด้วย Rust (ADR-011)

## 6. คุณภาพของ compiler

สิ่งที่ต้องมี:
- build ที่ให้ผลเหมือนเดิมทุกครั้ง
- incremental compilation
- ข้อความวินิจฉัยที่อ่านเข้าใจ
- source map และ debug info
- การลดการ crash ของ compiler ให้น้อยที่สุด
- IR verifier
- fuzz testing
- ขีดจำกัดทรัพยากรตอน compile
- การแยกให้ชัดระหว่าง bug ของ compiler กับพฤติกรรมที่ undefined หรือ unsafe ของผู้ใช้
