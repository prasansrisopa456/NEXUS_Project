<!-- source: 4fb23b459e97d639 -->
### ชนิดข้อมูล

#### Page

@@code@@

หนึ่งหน้าของผลลัพธ์จาก query

### ฟังก์ชัน

#### bytes

@@code@@

byte ที่ไม่ใช่ข้อความ

#### bytes_at

@@code@@

#### call

@@code@@

operation ใดก็ได้ เช่น `UpdateItem` หรือ `Scan` โดยให้ input ตามที่เอกสาร
อ้างอิงของ DynamoDB เขียนไว้

#### delete

@@code@@

ลบ item ที่มี key นี้ การไม่ได้ลบอะไรเลยไม่ถือเป็น error

#### flag

@@code@@

#### flag_at

@@code@@

#### get

@@code@@

item ที่มี key นี้ หรือไม่มีค่าเลย

#### item

@@code@@

item ที่ไม่มี attribute

#### number

@@code@@

ตัวเลขถูกส่งไปเป็นหลักตัวเลขของมัน จึงแม่นตรงไม่ว่าจะมีขนาดเท่าใด

#### number_at

@@code@@

จำนวนเต็มใน attribute หรือไม่มีค่าเลยถ้าไม่มี attribute นั้น ถ้าไม่ใช่ชนิด `N`
หรือถ้าไม่ใช่จำนวนเต็มที่ `i64` เก็บได้

#### put

@@code@@

เก็บ item แทนที่ item เดิมที่มี key เดียวกัน

#### put_new

@@code@@

เก็บ item เฉพาะเมื่อไม่มี item ใดใช้ key ของมันอยู่ โดยชื่อของ key คือ `key`
ถ้ามีอยู่แล้วจะได้ false

#### query

@@code@@

item ที่ตรงกับเงื่อนไขบน key เช่น `pk = :user`
โดยให้ `values` เก็บค่า `:user` (สร้างแบบเดียวกับ item) หนึ่งหน้าได้ไม่เกิน 1 MiB
ครั้งแรกให้ส่ง `json.Value.Null` เป็น `after` จากนั้นส่ง `next`
ของแต่ละหน้าต่อไปจนกว่าจะเป็น `Null`

#### text

@@code@@

#### text_at

@@code@@
