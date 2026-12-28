<!-- source: c05ce7eaa8039d3d -->
### ฟังก์ชัน

#### invoke

@@code@@

รัน function โดยระบุด้วยชื่อหรือ ARN พร้อม payload เป็น JSON แล้วให้ค่า
ที่มันส่งกลับมา function ที่ fail จะเป็น error ที่มี code
`FunctionError` และมีสิ่งที่ function บอกเป็นข้อความ

#### invoke_later

@@code@@

ส่ง payload เข้าคิวของ function โดยไม่รอให้มันรัน
Lambda จะลองรันซ้ำเมื่อการรันล้มเหลว function จึงอาจถูกรันมากกว่า
หนึ่งครั้ง
