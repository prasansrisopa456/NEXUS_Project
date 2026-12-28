<!-- source: 3f2469b4bdaae7c3 -->
### ชนิดข้อมูล

#### Set

@@code@@

public key ของเอกสาร JWKS

### ฟังก์ชัน

#### jwk

@@code@@

public key ในฐานะสมาชิกของเอกสาร JWKS ชื่อ `kid` เป็นสิ่งที่
server ซึ่ง sign token เผยแพร่ เพื่อให้ผู้อื่น verify ได้

#### parse_set

@@code@@

อ่านเอกสาร JWKS คือ `{"keys": [...]}` key ในนั้นที่เป็นชนิดซึ่ง
module นี้ไม่ใช้ หรือ key ที่ผิดรูปแบบ จะถูกตัดออก ส่วน
error มีไว้สำหรับข้อความที่ไม่ใช่เอกสารแบบนั้น

#### sign

@@code@@

token ที่มี claim ตาม `claims` ซึ่งเป็น JSON object และ sign ด้วย `key`
โดย `kid` ระบุชื่อ key ไว้ใน header เพื่อให้ผู้ที่มีชุดของ key
เลือกตัวที่ถูกต้องได้ จะเว้นว่างก็ได้ error `jwt.Error.Key`
มีไว้สำหรับ key ที่ sign token ไม่ได้ คือเป็นชนิดอื่น หรือเป็น RSA ที่ต่ำกว่า
2048 bit โปรแกรมจะหยุดถ้า `claims` ไม่ใช่ object

#### size

@@code@@

จำนวน key ที่ชุดนั้นมี key RSA ที่ต่ำกว่า 2048 bit ก็ถูกนับ
ด้วย แม้ว่ามันจะ verify อะไรไม่ผ่านเลย

#### verify

@@code@@

claim ของ `token` ถ้ามันถูก sign ด้วยครึ่งที่เป็น private ของ `key`
และเป็นไปตาม `rules` ซึ่งอัลกอริทึมในนั้นเป็น RS256, ES256 หรือ EdDSA และ
ตรงกับชนิดของ key มิฉะนั้น error จะเป็น `jwt.Error.Key` เช่นเดียวกับ key
RSA ที่ต่ำกว่า 2048 bit

#### verify_with_set

@@code@@

คือ `verify` ด้วย key ในชุดที่ token ระบุด้วย `kid`
token ที่ไม่ระบุจะได้รับการยอมรับ ถ้าชุดนั้นมี key ของ
อัลกอริทึมนั้นอยู่ตัวเดียวเท่านั้น
