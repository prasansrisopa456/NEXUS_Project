<!-- source: 2b73d403f543d097 -->
# 10 — สถาปัตยกรรมสำหรับการพัฒนาเกม

> **สถานะ: ทิศทางหลัง 1.0** เอกสารนี้บันทึกความตั้งใจไว้ เพื่อให้การออกแบบแกนหลักไม่ไปปิดทาง จะไม่เริ่มงานนี้ก่อนที่เกณฑ์จบของ v0.3 ใน `20-v0.1-scope.md` จะผ่าน ในเอกสารนี้ยังไม่มีอะไรถูกสร้าง: `std` ไม่มี module `game` และไม่มีกราฟิก เสียง หรือ input โค้ดในหัวข้อที่ 4 ปัจจุบันยัง compile ไม่ได้ เพราะ NEXUS ยังไม่มี closure

## 1. NEXUS ทำเกมได้ไหม?

ได้ ถ้าภาษาและ ecosystem ตั้งใจรองรับงานด้านเกม ตัวภาษาเองไม่ได้ให้ game engine มาโดยอัตโนมัติ NEXUS ต้องมี game runtime, abstraction ด้านกราฟิก, asset pipeline, เครื่องมือ editor และการเชื่อมต่อกับ platform

## 2. ลำดับเป้าหมายที่จะไต่ไป

1. เกมและเครื่องมือแบบ 2D
2. การ render และ simulation แบบ 3D
3. เกมหลายผู้เล่นแบบ client/server
4. ecosystem ที่มี engine และ editor ครบ

อย่าตั้งให้ engine ระดับ AAA ที่สมบูรณ์เป็นเงื่อนไขก่อน NEXUS 1.0

## 3. Module ของ game runtime

- `game.core`: lifecycle ของ application
- `game.loop`: timestep แบบคงที่และแบบแปรผัน
- `game.ecs`: entity, component, system
- `game.scene`: การจัดการ scene/world
- `game.render`: render graph และ render pass
- `game.gpu`: ทรัพยากร GPU และการส่งคำสั่ง
- `game.shader`: pipeline สำหรับ build shader
- `game.physics`: การชนและการจำลอง
- `game.audio`: เสียงแบบมีมิติและการ mix
- `game.input`: keyboard, pointer, การสัมผัส, controller
- `game.animation`: animation แบบ skeletal และ state machine
- `game.asset`: การ import, cache, streaming, hot reload
- `game.ui`: เครื่องมือ UI แบบ immediate/retained
- `game.network`: replication และ transport
- `game.debug`: การจับ frame และ profiling

## 4. Game loop

ใช้ timestep คงที่สำหรับ simulation ที่ต้องให้ผลแน่นอนในที่ที่จำเป็น และใช้ timestep แปรผันตามการ render สำหรับการแสดงผล การ render ควร interpolate ระหว่างสถานะของ simulation เมื่อเหมาะสม

@@code@@

นี่คือ API ของไลบรารีที่ใช้ประกอบคำอธิบาย game runtime คือชุดของ module และไม่เพิ่ม syntax ใดให้ภาษา

## 5. การออกแบบ ECS

ECS ควรยึดข้อมูลเป็นหลัก (data-oriented) และรองรับการเก็บข้อมูลที่เป็นมิตรกับ cache, กลยุทธ์แบบ archetype หรือ sparse set, การจัดตาราง system และการประกาศการเข้าถึงอย่างชัดเจน

system ควรประกาศว่าจะอ่านหรือเขียน component ชนิดใด scheduler รัน system แบบขนานได้ก็ต่อเมื่อความสัมพันธ์การพึ่งพาพิสูจน์ได้ว่าการเข้าถึงไม่ขัดกัน

## 6. Rendering

ให้ abstraction ด้านกราฟิกครอบ Vulkan, Direct3D 12, Metal และอาจรวมถึง WebGPU abstraction นี้ต้องไม่ลบความสามารถสำคัญของ platform ทิ้ง ต้องรองรับ:
- render graph
- command buffer
- resource barrier
- การ compile shader
- material และ pipeline
- การ stream texture และ mesh
- การทำ profiling ของ GPU
- การรับมือเมื่ออุปกรณ์หลุด (device loss)

## 7. ฟิสิกส์และเสียง

ฟิสิกส์และเสียงเริ่มจากการเชื่อมกับไลบรารีที่โตเต็มที่แล้ว โดยอยู่หลัง API ของ NEXUS ที่เสถียรได้ ไม่จำเป็นต้องเขียน engine เหล่านี้ขึ้นใหม่สำหรับต้นแบบเกมตัวแรก ต้องนิยามข้อกำหนดของ simulation แบบ deterministic และพฤติกรรมด้านเสียงที่ต่างกันในแต่ละ platform

## 8. การเล่นหลายคน

รองรับ client prediction, server authority, interpolation, การ replicate state, hook สำหรับชดเชย lag และข้อความ network ที่มีเวอร์ชัน อย่าสัญญาว่าลำพังตัวภาษาจะป้องกันการโกงได้

## 9. Editor และ hot reload

workflow การทำเกมแบบจริงจังต้องมี:
- ลำดับชั้นของ scene และ inspector
- asset browser และตัว import
- เครื่องมือสำหรับ material และ animation
- การเล่นทดสอบใน editor (play-in-editor)
- hot reload ของโค้ดและ asset ในที่ที่ปลอดภัย
- frame debugger และ profiler
- pipeline สำหรับ build และ export

hot reload ต้องนิยามว่าการเปลี่ยนแปลงแบบใดนำไปใช้ได้อย่างปลอดภัย การเปลี่ยนโครงสร้างของชนิดข้อมูลอาจต้อง restart world หรือ process

## 10. Milestone แรกด้านเกมที่แนะนำ

สร้างตัวอย่าง 2D ขนาดเล็กที่มี input, sprite, เสียง, การชน, การโหลด asset และการทำ package จากนั้นสร้างตัวอย่าง 3D ที่มีกล้อง, mesh, material, แสง และ profiling ของ GPU หลังจากสองอย่างนี้แล้วเท่านั้นจึงค่อยกำหนดขอบเขตของ editor เต็มรูปแบบ
