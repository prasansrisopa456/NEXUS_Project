<!-- source: 483bb96dc0d3e5ef -->
# 09 — สถาปัตยกรรม GPU และ SIMD

> **สถานะ: ทิศทางหลัง 1.0** เอกสารนี้บันทึกความตั้งใจไว้ เพื่อให้การออกแบบแกนหลักไม่ไปปิดทาง จะไม่เริ่มงานนี้ก่อนที่เกณฑ์จบของ v0.3 ใน `20-v0.1-scope.md` จะผ่าน ในเอกสารนี้ยังไม่มีอะไรถูกสร้าง: ยังไม่รองรับ GPU และยังไม่มีชนิด vector โปรแกรมเรียกไลบรารี C สำหรับงานแบบนี้ได้ด้วย `extern` (`27-cognitive-standard.md` หัวข้อที่ 5)

## 1. เป้าหมาย

รองรับงานคำนวณตัวเลขและงานแบบขนานที่ต้องการ throughput สูง โดยไม่ทำให้ความซับซ้อนเฉพาะของ GPU กลายเป็นส่วนหนึ่งของ syntax พื้นฐานของภาษา

## 2. CPU SIMD

ให้ชนิด vector และ operation ที่ใช้ข้าม platform ได้ พร้อม:
- การตรวจจับความสามารถของเครื่องเป้าหมาย
- ทางสำรองแบบ scalar
- กฎเรื่อง alignment
- API สำหรับ load/store ที่ปลอดภัย
- intrinsic แบบ unsafe ที่เรียกอย่างชัดเจนในที่ที่จำเป็น
- ตัวเลือกโหมด floating-point ที่ให้ผลทำซ้ำได้

## 3. โมเดลของ GPU

แยกโค้ดฝั่ง host ออกจาก kernel ฝั่ง device buffer, texture, command queue และ synchronization fence ของ GPU มี lifetime ของทรัพยากรที่ต่างจาก object ธรรมดาบน CPU

ตัวอย่าง API:

@@code@@

นี่คือ API เชิงแนวคิด ไม่ใช่ syntax ขั้นสุดท้าย

## 4. กลยุทธ์ด้าน backend

ใช้ abstraction ที่ใช้ข้าม platform ได้สำหรับ operation ทั่วไป และใช้ backend ของผู้ผลิตหรือแบบ native ในที่ที่จำเป็น ประเมิน Vulkan compute, Metal, Direct3D 12 และ WebGPU ตามความต้องการของเป้าหมาย การเชื่อมต่อเฉพาะกับ CUDA อาจมีให้เป็น package เสริมใน ecosystem แต่อย่าทำให้แกนของภาษาใช้ได้กับ NVIDIA เท่านั้น

## 5. Toolchain ของ shader และ kernel

สิ่งที่ต้องนิยาม:
- subset ของภาษาที่ใช้เขียน kernel
- ความเข้ากันได้ของชนิดข้อมูลระหว่าง host กับ device
- address space ของหน่วยความจำ
- กฎของ workgroup และ synchronization
- การ compile และ cache shader
- reflection และ layout ของ binding
- การรองรับ debug และ profiling

## 6. การเชื่อมกับ AI

ช่วงแรก operation ของ tensor, inference runtime และ format ของโมเดลควรเป็นไลบรารีและ binding การทำ optimization ของ tensor ในตัว compiler อาจเป็นโปรเจกต์ในภายหลัง เมื่อ abstraction ของ GPU และ SIMD เสถียรแล้ว
