<!-- source: 888ad2064edd2670 -->
# 03 — ระบบชนิดข้อมูล (Type System)

> เอกสารนี้คือข้อเสนอ compiler มี `i32`, `i64`, `f64`, `bool`, `str`, `String`, `Ptr`, struct, enum, `List<T>`, `Arena<T>` และ `Handle<T>`, `Shared<T>`, `Option<T>`, `Result<T, E>`, ชนิดฟังก์ชัน และ `Bound<fn>` พร้อม generic และ trait ที่ dispatch แบบ static มันยังไม่มีตัวเลขความกว้างอื่น, `char`, tuple, array, closure, associated type, dynamic dispatch หรือ effect ส่วนหนึ่งของ list หรือ string ยืมได้ เช่น `&items[1..]` แต่ไม่ใช่ชนิดข้อมูลที่เขียนระบุให้ค่าได้ กฎตามที่สร้างจริงอยู่ใน `02-language-specification.md` หัวข้อที่ 3 และ 10 และใน `20-v0.1-scope.md`

## 1. เป้าหมาย

ให้การรับประกันตั้งแต่ตอน compile โดยไม่ต้องเขียน annotation มากเกินไป ระบบชนิดข้อมูลควรแสดงความหมายได้มากพอสำหรับงาน systems และการเขียนเกม ขณะที่ข้อความวินิจฉัยยังเข้าใจได้

## 2. ชนิดข้อมูลหลัก

- จำนวนเต็มความกว้างคงที่: `i8`…`i128`, `u8`…`u128`
- เลขทศนิยม: `f16` ในที่ที่รองรับ, `f32`, `f64`
- `bool`, `char`, `String`
- tuple และ array
- slice และ span
- struct และ enum
- ชนิดฟังก์ชันและ closure
- `Option<T>` และ `Result<T, E>`
- การยืมแบบ second-class (เก็บใน field ไม่ได้) และ region handle
- handle ของ task, actor และทรัพยากร GPU ใน module ของแต่ละเรื่อง

หลีกเลี่ยงจำนวนเต็มขนาดตาม platform ที่กำกวมใน public interface เว้นแต่ความกว้างของมันระบุชัดใน ABI ของเป้าหมาย

## 3. Static typing และการอนุมานชนิด

ใช้ static typing อนุมานชนิดของตัวแปร local เมื่อ expression ไม่กำกวม และบังคับให้เขียน annotation ที่ขอบของ public API ในจุดที่การอนุมานจะทำให้ interface ไม่เสถียรหรือไม่ชัดเจน

## 4. Generics

Generics ควรรองรับ monomorphization สำหรับโค้ดที่เน้นประสิทธิภาพ พร้อมทางเลือกเป็น type erasure หรือ dynamic dispatch ในที่ที่ขนาดโค้ดสำคัญ การออกแบบต้องระบุ:
- ข้อจำกัดด้วย trait/interface
- associated type
- นโยบายเรื่อง specialization (ช่วงแรกไม่ควรมี specialization ที่ไม่เสถียร)
- พฤติกรรมของ generic ใน ABI
- ขีดจำกัดของการประเมินค่าตอน compile

## 5. Trait และ interface

ใช้โมเดล abstraction ที่สอดคล้องกันเป็นหนึ่งเดียวสำหรับพฤติกรรมที่ใช้ร่วมกัน trait เป็นแบบ nominal โดยต้องมี `impl` ที่เขียนชัดเจนสำหรับแต่ละชนิดข้อมูล (ADR-002) และ compiler ของ v0.3 dispatch แบบ static ส่วน dynamic dispatch ควรต้องระบุชัด หรืออนุมานได้เฉพาะภายใต้กฎที่นิยามไว้ดีเท่านั้น

## 6. ชนิดข้อมูลแบบ algebraic

enum ที่มี payload และการ match pattern ที่ครบทุกกรณีควรเป็นความสามารถหลัก การตรวจว่าครบทุกกรณีมีประโยชน์เป็นพิเศษกับการจัดการ error และ logic ของสถานะในเกม

## 7. ระบบ effect

effect annotation ที่เสนอใช้อธิบายความสามารถที่สังเกตได้จากภายนอก เช่น:
- `IO`
- `Network`
- `GPU`
- `Spawn`
- `Unsafe`
- `Clock`
- `Random`

effect ควรได้จากการอนุมานภายในในที่ที่ทำได้อย่างปลอดภัย ขณะที่ขอบของ public API ประกาศข้อจำกัดได้ อย่าทำให้ effect กลายเป็นภาระ annotation ที่ซับซ้อนเกินไป

ระบบ effect ไม่อยู่ใน v0.1–v0.3 จะออกแบบหลังจากโมเดลหน่วยความจำผ่านการตรวจสอบแล้ว effect เฉพาะสาขางานอย่าง `GPU` อยู่หลัง 1.0

## 8. ความถูกต้อง (soundness) ของระบบชนิดข้อมูล

ก่อน 1.0 ต้องมีเอกสารเรื่อง:
- subtyping และ variance
- กฎเรื่อง aliasing
- กฎการ capture ของ closure
- soundness ของ generic
- ความหมายของการเริ่มต้นค่าและการ drop
- ทางออกไปหา FFI
- ปฏิสัมพันธ์ระหว่าง effect, task แบบ async และการยกเลิก
