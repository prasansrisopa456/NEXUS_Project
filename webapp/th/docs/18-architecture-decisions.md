<!-- source: e948da582b970664 -->
# 18 — Architecture Decision Records (ทะเบียนเบื้องต้น)

รายการเหล่านี้คือหัวข้อที่ต้องตัดสินใจ ไม่ใช่การตัดสินใจขั้นสุดท้าย แต่ละข้อต้องได้ข้อยุติผ่าน ADR ที่มีทางเลือก หลักฐาน และผลที่ตามมา

ข้อที่ compiler เลือกทิศทางไปแล้ว: ADR-001 ตามที่เสนอ; ADR-002 ตัดสินแล้ว; ADR-003 ใช้ thread ที่มี group เป็นเจ้าของ โดยไม่มี actor (`25-concurrency-threads.md`; ส่วนความผิดพลาดทำอะไรบ้างอยู่ใน `26-failure-isolation.md`); ADR-004 มีระดับเดียวคือ NIR; ADR-005 LLVM; ADR-009 ใช้ checksum ใน `nexus.sum` โดยไม่มีการลงลายเซ็น; ADR-011 Rust ส่วน ADR-012 เจ้าของยังไม่ได้ยืนยัน

## ADR-001: โมเดลหน่วยความจำ (Memory model)
ทางเลือก: โมเดลแบบ borrow/affine, โมเดลที่ใช้ region เป็นหลัก, แบบผสมระหว่าง ownership กับ managed heap ให้ประเมินเรื่องความใช้ง่าย, soundness, เวลา compile, overhead ตอนรัน และปฏิสัมพันธ์กับ async

**ทิศทางที่เสนอ:** ความเป็นเจ้าของแบบมีเจ้าของคนเดียว, การยืมแบบ second-class และ region ที่ใช้ handle ที่มีการตรวจ; การนับ reference มีให้ในรูปไลบรารี; ไม่มี tracing collector จะตรวจยืนยันด้วย v0.2–v0.3

## ADR-002: ระบบชนิดข้อมูล
ทางเลือก: nominal type ร่วมกับ trait, structural interface หรือแบบผสมที่มีข้อจำกัด ต้องนิยาม generic, variance, dynamic dispatch และการประมวลผลตอน compile

**ตัดสินแล้ว (2026-12-26 โดยเจ้าของโปรเจกต์):** ใช้ nominal trait ที่ต้องมี `impl` อย่างชัดแจ้ง ชนิดข้อมูลจะ implement trait ก็เฉพาะที่มี `impl Trait for Type` บอกไว้ และ type parameter ต้องระบุ trait ที่ต้องการ เช่น `fn show_all<T: Show>(...)` การ dispatch เป็นแบบ static: compiler สร้าง generic function หนึ่งสำเนาต่อแต่ละชนิดข้อมูลที่ใช้กับมัน ส่วน dynamic dispatch เป็นอีกขั้นหนึ่งในภายหลังซึ่งแยกต่างหาก จะเพิ่มถ้า HTTP server ของ v0.3 ต้องใช้ ผลคือ server ไม่ต้องใช้ และ interface ของฐานข้อมูลก็ไม่ต้องใช้เช่นกัน (`24-production-plan.md`) เรื่อง variance และการประมวลผลตอน compile ยังเปิดอยู่

## ADR-003: โมเดลการทำงานพร้อมกัน
ทางเลือก: structured task ร่วมกับ actor, ให้ actor มาก่อน หรือแกนที่มีแต่ task แล้วมีไลบรารี actor ต้องนิยาม semantics ของการยกเลิก ความผิดพลาด และการจัดตารางรัน

## ADR-004: การออกแบบ IR
นิยามจำนวนระดับของ IR, การแทนค่า ownership, effect, operation ของ task, ข้อมูลสำหรับ debug และ invariant ที่ใช้ตรวจสอบความถูกต้อง

## ADR-005: กลยุทธ์ของ backend
เริ่มต้น (bootstrap) ด้วย LLVM หรือ backend อื่นที่เป็นที่ยอมรับแล้ว; ตัดสินว่าเมื่อใดจึงคุ้มที่จะมี backend ของตัวเอง

**ทิศทางที่เสนอ:** ใช้ LLVM อย่างเดียว ตลอดจนถึง 1.0

## ADR-006: การ link กับ runtime
เลือก runtime แบบ static/เล็กที่สุด, runtime เต็มรูปแบบที่เป็นตัวเลือกเสริม และขอบเขตของ ABI

## ADR-007: กลยุทธ์ด้าน GPU
หลัง 1.0 เลือก abstraction แบบ portable, backend แบบ native, ภาษา shader และขั้นตอนการ compile kernel

## ADR-008: สถาปัตยกรรมสำหรับเกม
หลัง 1.0 เลือกโมเดลการเก็บข้อมูลของ ECS, การออกแบบ render graph, กลยุทธ์รูปแบบไฟล์ asset และนโยบายการเชื่อมต่อกับ physics/เสียง

## ADR-009: ความน่าเชื่อถือของ package
เลือกการลงลายเซ็นของ registry, การพิสูจน์แหล่งที่มา (provenance), sandboxing, การหา dependency และพฤติกรรมตอน offline

## ADR-010: ABI และความเข้ากันได้
นิยามว่าเมื่อใดจึงสัญญาเรื่องความเสถียรของ ABI และ edition ของภาษากับความเข้ากันได้ของไลบรารีมาตรฐานทำงานอย่างไร

## ADR-011: ภาษาที่ใช้สร้าง
เลือกภาษาที่ใช้เขียน bootstrap compiler และตัดสินว่า self-hosting เป็นเป้าหมายหรือไม่

**ทิศทางที่เสนอ:** Rust; self-hosting ไม่ใช่เป้าหมายของ 1.0

## ADR-012: จุดยืนของโปรเจกต์
ยืนยันผู้ใช้เป้าหมายและแนวคิดหลักใน `00-positioning.md` การตัดสินใจข้อนี้มาก่อนข้ออื่นทั้งหมด
