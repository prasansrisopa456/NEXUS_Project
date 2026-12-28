<!-- source: 7a99057a0ade54b6 -->
### ชนิดข้อมูล

#### Fields

@@code@@

field ของบรรทัด เรียงตามลำดับที่เพิ่มเข้ามา

#### Level

@@code@@

บรรทัดนั้นสำคัญแค่ไหน

#### Logger

@@code@@

บรรทัดจะส่งไปที่ไหน และบรรทัดใดจะถูกเขียน

### ฟังก์ชัน

#### debug

@@code@@

#### debug_with

@@code@@

#### error

@@code@@

#### error_with

@@code@@

#### fields

@@code@@

ยังไม่มี field

#### flag

@@code@@

เพิ่ม field ที่เป็นจริงหรือเท็จ

#### format

@@code@@

บรรทัดอย่างที่จะถูกเขียนออกไป พร้อมตัวจบบรรทัด สำหรับเวลา
`unix` นี่คือสิ่งที่ฟังก์ชันอื่นเขียน มีไว้สำหรับ
test และสำหรับโปรแกรมที่ส่งบรรทัดของตัวเองไปที่อื่น

#### info

@@code@@

#### info_with

@@code@@

#### int

@@code@@

เพิ่ม field ที่เป็นจำนวนเต็ม

#### json

@@code@@

logger ที่เขียนบรรทัดแบบ JSON ของ level `Info` ขึ้นไป

#### new

@@code@@

logger ที่เขียนบรรทัดแบบข้อความของ level `Info` ขึ้นไป

#### number

@@code@@

เพิ่ม field ที่เป็นตัวเลข

#### text

@@code@@

เพิ่ม field ที่มีค่าเป็นข้อความ

#### warn

@@code@@

#### warn_with

@@code@@

#### write

@@code@@

เขียนบรรทัดของ `level` พร้อม field ถ้า logger เขียน
level นั้น

#### writes

@@code@@

บอกว่า logger เขียนบรรทัดของ `level` หรือไม่ ให้ถามก่อนทำงานที่
ทำเพียงเพื่อสร้าง field ของบรรทัด
