<!-- source: 1a66c61adb3a4df8 -->
### ชนิดข้อมูล

#### Error

@@code@@

สาเหตุที่ข้อความไม่ใช่ JSON และตำแหน่งที่ผิด

#### Value

@@code@@

ค่า JSON หนึ่งค่า

### ฟังก์ชัน

#### at

@@code@@

member `name` ของ object ถ้า `value` เป็น object ที่มี member นั้น

#### at_mut

@@code@@

แบบเดียวกัน สำหรับแก้ไข member หรือนำมันออกมาด้วย `exchange`

#### int_at

@@code@@

จำนวนเต็มใน member `name` ของ object ถ้าเป็นจำนวนที่ `f64`
เก็บได้ตรงค่าพอดี

#### number_at

@@code@@

ตัวเลขใน member `name` ของ object

#### object

@@code@@

object ที่ไม่มี member สำหรับ `set` member ใส่เข้าไป

#### parse

@@code@@

ค่าที่ `text` แทน ซึ่งต้องเป็นเอกสาร JSON ครบหนึ่งชุด

#### set

@@code@@

กำหนด member `name` ของ object โปรแกรมจะหยุดถ้า `value`
ไม่ใช่ object

#### text

@@code@@

string ในฐานะค่าหนึ่งค่า

#### text_at

@@code@@

สำเนาของข้อความใน member `name` ของ object

#### write

@@code@@

ค่าในรูปข้อความ JSON แบบไม่มีช่องว่าง ตัวเลขที่ไม่เป็นค่าจำกัด (not finite)
จะเขียนเป็น `null` เพราะ JSON ไม่มีข้อความแทนค่านั้น
