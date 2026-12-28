<!-- source: 75a1925d85d3816f -->
# 13 — FFI และ Platform Abstraction

**สถานะ:** หัวข้อที่ 2.1 บอกว่า FFI ส่วนไหนสร้างแล้ว (รายละเอียดทั้งหมดอยู่ใน `20-v0.1-scope.md` หัวข้อที่ 10 ขั้นที่ 4) ส่วนที่เหลือคือข้อเสนอ ของหัวข้อที่ 4 นั้น `std` มีนาฬิกา, thread, ไฟล์ และ socket แต่ไม่มี memory mapping, dynamic library, การจัดการ signal หรือ surface ของ GPU platform ที่รองรับคือ macOS บน Apple Silicon และ Linux x86-64 ไม่รองรับ Windows

## 1. ทำไม FFI ถึงสำคัญ

ภาษาใหม่ไม่สามารถสร้าง API ของระบบปฏิบัติการ, driver ของ GPU, codec, client ของฐานข้อมูล และ middleware ด้านเกมทุกตัวขึ้นใหม่ได้ การทำงานร่วมกับของเดิมได้จึงจำเป็นต่อการที่จะมีคนนำไปใช้

## 2. FFI ช่วงแรก

ให้ความสำคัญกับ C ABI:
- calling convention
- layout ของ struct
- alignment และ padding
- การโอนความเป็นเจ้าของ
- callback
- การแปลง error
- opaque handle
- สัญญาเรื่อง thread safety

การทำงานร่วมกับ C++ วางเป็นชั้นซ้อนขึ้นมาได้ด้วย binding ที่สร้างอัตโนมัติ หรือ wrapper ที่เข้ากันได้กับ C อย่าสัญญาว่า release แรกจะเข้ากันได้กับ C++ ABI แบบไม่มีข้อจำกัด

## 2.1 สิ่งที่ compiler ตัว bootstrap มี (v0.3)

ส่วนแรกของเรื่องนี้สร้างแล้ว รายละเอียดและขีดจำกัดอยู่ใน `docs/20-v0.1-scope.md` หัวข้อที่ 10 ขั้นที่ 4

@@code@@

จากรายการข้างบน: calling convention และ layout ของ struct ปล่อยให้ C compiler จัดการ โดยมัน compile ฟังก์ชันเล็กๆ หนึ่งตัวให้การเรียกแต่ละจุดที่ต้องใช้ แล้ว optimizer ก็ inline ฟังก์ชันนั้น, callback คือฟังก์ชันของค่าธรรมดา ระบุด้วย `fn_ptr` ส่วน opaque handle คือ `Ptr` ซึ่งโค้ด NEXUS ถือไว้และเปรียบเทียบได้ และอ่านได้ใน `unsafe` เท่านั้น การโอนความเป็นเจ้าของ การแปลง error และสัญญาเรื่อง thread safety ยังเขียนแสดงในภาษาไม่ได้: ต้องดูแลด้วยมือในฟังก์ชันที่ปลอดภัยซึ่งห่อการเรียกนั้นไว้

ฟังก์ชันของโปรแกรมที่โค้ด C เพียงแค่ถือส่งต่อ โดยไม่ได้เรียกเอง จะผ่านไปในรูปของ address: `fn_to_ptr(handler)` ให้ `Ptr` และ `unsafe { ptr_to_fn(address) }` เอาฟังก์ชันกลับคืนมาในที่ที่มีการเขียนชนิดของมันกำกับ ฟังก์ชันที่มี state ไปด้วยวิธีเดียวกันด้วย `bound_into_ptr` และ `ptr_into_bound` ใน `unsafe` โดย `std/task` ส่ง task ให้ thread ของมันด้วยวิธีนี้ HTTP server ก็เคยใช้วิธีนี้กับ handler ก่อนจะเปลี่ยนมาสร้างบน `std/task` ส่วนหนึ่งของ string ที่ยืมมา คือ `&text[a..b]` มี address และความยาวให้โค้ด C จาก `string_ptr` และ `string_len` แต่ไม่มี byte 0 ต่อท้าย `string_cstr` จึงปฏิเสธมัน

string ที่ส่งให้ C ด้วย `string_ptr` หรือ `string_cstr` ถูกอ่านอย่างเดียว: byte 0 ที่ต่อท้ายข้อความถูกรักษาไว้ตรงนั้นโดยสิ่งใดก็ตามที่เปลี่ยน string ดังนั้น thread ที่ใช้การยืมของ string ตัวเดียวกันจึงส่งให้ C ได้ทุก thread

ขีดจำกัดข้อหนึ่งที่ไลบรารีมาตรฐานเจอ: struct ที่มี `Drop` ข้ามไปฝั่ง C แบบ by value ไม่ได้ ข้อที่สองหมดไปแล้ว: ไฟล์ C ที่ module ในสองไดเรกทอรีอ้างถึง (`"h.c"` กับ `"../h.c"`) ถูก compile ครั้งเดียว

## 3. ขอบเขตด้านความปลอดภัย

pointer และ callback จากภายนอกถือว่า unsafe เว้นแต่จะถูกห่อด้วย interface ที่ปลอดภัยและตรวจยืนยันแล้ว ต้องมีเอกสารเรื่อง lifetime, aliasing, thread affinity และพฤติกรรมเมื่อเกิด error

## 4. ชั้นของ platform

ทำ abstraction ครอบนาฬิกา, thread, ไฟล์, socket, memory mapping, dynamic library, signal และการสร้าง surface ของ GPU ให้พฤติกรรมเฉพาะ platform ยังมองเห็นได้ในจุดที่มีผลต่อความถูกต้องหรือประสิทธิภาพ

## 5. นโยบาย ABI

อย่าเพิ่งตรึง public ABI ให้เสถียรก่อนเวลาอันควร ช่วงแรกให้ใช้ static linking หรือ interface ของ runtime ที่มีเวอร์ชัน นิยามความเสถียรของ ABI หลังจากที่ layout ของ object, generic, exception/unwinding และรูปแบบแทน async task สุกงอมแล้วเท่านั้น
