<!-- source: 2bfded3a6c160863 -->
# 07 — สถาปัตยกรรมและ profile ของ runtime

> เอกสารนี้คือข้อเสนอ สิ่งที่มีอยู่จริงคือ runtime เล็กๆ เขียนด้วย C (`compiler/src/runtime.c`) และใน `std` มี thread กับ connection ที่รอได้โดยไม่ต้องใช้ thread (`25-concurrency-threads.md`) และการส่งข้อความไปหา connection เหล่านั้น (`29-waiting-connections.md`) task ที่ fail จะถูก unwind และจบไปเพียงตัวเดียว (`26-failure-isolation.md`) ยังไม่มี scheduler, ไม่มี actor runtime, ไม่มีการเลือก profile หรือ mode และไม่มี metrics ของ runtime

## 1. หลักคิดของ runtime

รักษา runtime ส่วนขั้นต่ำให้เล็ก ระบบย่อยที่เป็นทางเลือกควรถูก link เข้ามาเมื่อจำเป็นต้องใช้เท่านั้น compiler กับ runtime ต้องตกลงตรงกันเรื่อง layout ของ object, calling convention, ABI ของ task, การส่งต่อ error และกฎของ unwind กับการเก็บกวาด

## 2. ส่วนประกอบ

- allocator และบริการด้าน memory region
- task scheduler
- reactor สำหรับ async I/O
- synchronization primitive
- actor runtime
- การรายงาน panic และ error
- การรองรับ stack และ unwind
- การเชื่อมกับ TLS และ thread
- hook สำหรับ profiling และ tracing
- distributed transport แบบเลือกใช้ได้ (หลัง 1.0)

## 3. Execution profile

profile คือการตั้งค่าตอน build ไม่ใช่ภาษาคนละสำเนียง

| Profile | ส่วนประกอบโดยทั่วไป | ขอบเขต |
|---|---|---|
| Server | async I/O, HTTP, client ของฐานข้อมูล, observability | 1.0 |
| System | runtime ขั้นต่ำ, FFI, atomic, interface ของระบบปฏิบัติการ | 1.0 |
| AI | ไลบรารี tensor และ GPU, data pipeline | หลัง 1.0 |
| Game | frame scheduler, ECS, rendering, เสียง, input | หลัง 1.0 |
| Distributed | actor, transport, discovery และ tracing | หลัง 1.0 |
| Embedded | allocator แบบจำกัด, subset ทำนอง no_std, HAL ของ hardware | หลัง 1.0 |

## 4. Runtime mode

- **Minimal:** การจองหน่วยความจำพื้นฐาน การจัดการ error และการรองรับ platform
- **Concurrent:** task scheduler และ async I/O
- **Full:** actor, supervision และการวินิจฉัย ส่วนบริการ distributed แบบเลือกใช้ได้อยู่หลัง 1.0
- **Game (หลัง 1.0):** นาฬิกาของ frame, job system, บริการด้าน asset และทรัพยากร GPU

## 5. Observability

metrics ของ runtime ควรมีจำนวนครั้งที่จองหน่วยความจำ, จำนวน byte ที่ยังใช้อยู่, จำนวน task, ความลึกของคิว, latency ของ scheduler, เวลารอ I/O, ความลึกของ mailbox ของ actor และ metrics ของ GPU แบบเลือกได้ metrics ต้องมี overhead ต่ำและตั้งค่าได้
