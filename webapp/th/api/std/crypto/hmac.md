<!-- source: 6253fa9248355597 -->
### ฟังก์ชัน

#### equal

@@code@@

บอกว่า `a` กับ `b` เป็น byte ชุดเดียวกันหรือไม่ ให้ใช้ฟังก์ชันนี้ ไม่ใช่
`string_eq` เมื่อเปรียบเทียบค่า hash ที่ client ส่งมากับค่าที่ถูกต้อง
เวลาที่ใช้ไม่บอกว่า byte ช่วงต้นถูกต้องกี่ตัว
บอกเพียงว่าความยาวต่างกันหรือไม่

#### sum_sha1

@@code@@

HMAC ที่ใช้ SHA-1 ได้ 20 byte สำหรับ protocol ที่ระบุให้ใช้ ดู
`std/crypto/sha1`

#### sum_sha256

@@code@@

HMAC ที่ใช้ SHA-256 ของ `message` ภายใต้ `key` ได้ 32 byte

#### sum_sha384

@@code@@

HMAC ที่ใช้ SHA-384 ได้ 48 byte

#### sum_sha512

@@code@@

HMAC ที่ใช้ SHA-512 ได้ 64 byte
