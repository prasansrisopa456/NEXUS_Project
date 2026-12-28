<!-- source: 676b4a2beef236db -->
### ชนิดข้อมูล

#### Config

@@code@@

#### Credentials

@@code@@

key ที่ใช้เซ็น request

#### Error

@@code@@

สาเหตุที่ request fail

#### Param

@@code@@

ชื่อและค่าหนึ่งคู่ของ query หรือของ form ที่ยังไม่ได้ encode

#### Request

@@code@@

request ไปยัง service ที่ยังไม่ได้เซ็น

### ฟังก์ชัน

#### add_header

@@code@@

#### authorization

@@code@@

header `Authorization` ของ request โดย `path` คือ path ตามรูปที่
ใช้เซ็น, `query` คือค่าที่ `query_string` ให้, `headers` คือ header ทุกตัวที่จะ
เซ็น ซึ่งต้องมี `host` และ `x-amz-date` อยู่ด้วย, `payload` คือ SHA-256
ของ body ในเลขฐาน 16 และ `date` คือค่าที่ `stamp` ให้

#### base_url

@@code@@

ที่อยู่ที่ใช้ติดต่อ service คือ endpoint ในการตั้งค่า หรือ
`https://{host}.{region}.amazonaws.com` โดยไม่มี path

#### config

@@code@@

การตั้งค่าโดยให้ key มาเอง key ควรอยู่ใน environment หรือ
file `.env` ไม่ใช่ใน source code ดู `from_env`

#### credentials

@@code@@

credential ที่ request ซึ่งเซ็นตอนนี้จะใช้ โดยจะดึงมาหรือ
ต่ออายุให้ถ้าจำเป็น

#### encode

@@code@@

ข้อความที่ทุก byte ซึ่งไม่ใช่ตัวอักษร ตัวเลข `-`, `.`,
`_` หรือ `~` ถูกเขียนเป็น `%XX` ซึ่งเป็นวิธีที่ AWS ใช้เซ็น เมื่อใช้
`keep_slash` เครื่องหมาย `/` จะคงไว้ตามเดิม เหมือนใน path

#### failure

@@code@@

error ที่ไม่ได้มาจาก service

#### from_env

@@code@@

การตั้งค่าจาก environment โดยใช้ชื่อเดียวกับที่เครื่องมือของ AWS
ใช้ ซึ่ง `os.load_env` เติมให้ได้จาก file `.env` ได้แก่ `AWS_REGION`
หรือ `AWS_DEFAULT_REGION`, `AWS_ACCESS_KEY_ID`,
`AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN` และ `AWS_ENDPOINT_URL`
สำหรับตัวแทนจำลอง ถ้าไม่มี key อยู่ในนั้น จะใช้ credential ของ
container (`AWS_CONTAINER_CREDENTIALS_RELATIVE_URI` หรือ `_FULL_URI`)
หรือของ role ของ EC2 instance

#### is

@@code@@

บอกว่า code ของ error ตรงกับค่านี้หรือไม่

#### json_call

@@code@@

service ที่สื่อสารด้วย JSON โดยระบุ operation ใน `X-Amz-Target` อย่างที่
DynamoDB, SQS, Secrets Manager และ SSM ทำ ตัวอย่างเช่น สำหรับ
`AmazonSQS.SendMessage` ค่า `prefix` คือ `AmazonSQS` และ `operation` คือ
`SendMessage` ส่วน `version` คือ `1.0` หรือ `1.1`

#### param

@@code@@

#### presigned_url

@@code@@

URL ที่ให้ผู้ที่ถือมันส่ง request ได้หนึ่งแบบโดยไม่ต้องมี key จนครบ
`seconds` วินาทีนับจาก `unix` (นานที่สุด 7 วัน) `base` คือ scheme, host
และ port เช่น `https://bucket.s3.us-east-1.amazonaws.com` และ
`path` คือ path ที่ encode แล้ว

#### query_string

@@code@@

query ของ URL ที่ encode แล้ว และเรียงตามลำดับที่ใช้เซ็น

#### request

@@code@@

`POST /` ไปยัง service ที่ host มีชื่อของ service นั้น

#### retryable

@@code@@

บอกว่า request เดิมอาจสำเร็จในภายหลังได้หรือไม่ คือเมื่อ network fail,
service fail หรือถูกเรียกถี่เกินไป ส่วนการส่งซ้ำจะปลอดภัยหรือไม่
เป็นเรื่องที่ผู้เรียกต้องตัดสินเอง เพราะข้อความอาจถูกส่งไปแล้วแม้จะ
ไม่ได้รับคำตอบกลับมา

#### send

@@code@@

เซ็น request ส่งผ่าน connection ของตัวเอง แล้วให้
คำตอบ คำตอบที่ไม่ได้อยู่ในช่วง 200 ถึง 299 ถือเป็น error ฟังก์ชันนี้
คือสิ่งที่ module ของ service ต่างๆ สร้างขึ้นจาก และเป็นวิธีเรียก service
ที่ยังไม่มี module

#### stamp

@@code@@

`20150830T123600Z` ซึ่งเป็นรูปแบบเวลาที่ request ใช้

#### trust

@@code@@

เชื่อถือ certificate ของ `pem` เพิ่มด้วย สำหรับ endpoint ที่ระบบ
ไม่รู้จัก certificate ของมัน

#### xml_elements

@@code@@

สิ่งที่อยู่ข้างใน element `<tag>` แต่ละตัวของคำตอบแบบ XML ตามลำดับ
และตามที่เขียนไว้ในนั้น element ที่อยู่ข้างในจะมี tag ของมันเองติดมา ฟังก์ชันนี้มีไว้สำหรับ
คำตอบของ AWS ซึ่ง element ที่เก็บค่าไม่มี attribute
และไม่มี element ที่ซ้อนอยู่ใน element ชื่อเดียวกัน

#### xml_text

@@code@@

ข้อความของ element `<tag>` ตัวแรก โดยแปลง `&amp;` และรหัสทำนองเดียวกัน
กลับเป็นอักขระเดิม
