<!-- source: 9d63951dfeb2e982 -->
### ชนิดข้อมูล

#### Entry

@@code@@

#### Map

@@code@@

### ฟังก์ชัน

#### contains

@@code@@

#### find

@@code@@

index ของ entry ที่มี key นี้ สำหรับใช้เป็น `m.entries[i]`

#### get

@@code@@

ค่าของ key ณ ที่ที่มันอยู่ ไม่มีการคัดลอกอะไรเลย

#### get_mut

@@code@@

ค่าของ key สำหรับแก้ไขมัน ณ ที่ที่มันอยู่

#### insert

@@code@@

เพิ่ม entry หรือแทนค่าของ entry ที่มีอยู่แล้ว และคืน
ค่าที่ถูกแทนกลับมา

#### len

@@code@@

#### new

@@code@@

#### remove

@@code@@

นำ entry ออกและคืนค่าของมัน entry สุดท้ายจะย้าย
มาเติมช่องที่ว่าง ลำดับของ entry จึงเปลี่ยน
