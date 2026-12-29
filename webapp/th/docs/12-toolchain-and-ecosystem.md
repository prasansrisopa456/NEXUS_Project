<!-- source: dc3e5a5f7d3ae3a4 -->
# 12 — Toolchain และ Ecosystem

**สถานะ:** สร้างแล้วบางส่วน หัวข้อที่ 1 และ 2 บอกสิ่งที่มีอยู่จริง ของหัวข้อที่ 3 มีเพียงตัวสร้างเอกสาร (`nexus doc`) และตัวรัน test (`nexus test`) หัวข้อที่ 4 ยังไม่เริ่ม ส่วนหัวข้อที่ 5 มีเพียงการที่ `clang` ไม่ต้อง compile module ที่ไม่ได้เปลี่ยนซ้ำ ยังไม่มีการ compile แบบขนาน, cross-compilation หรือ build script บันทึกตามที่สร้างจริงของเรื่อง package คือ `20-v0.1-scope.md` หัวข้อ "Packages"

## 1. CLI

สิ่งที่มีอยู่: `nexus build`, `run`, `test`, `check`, `emit-ir` และ `emit-llvm` สำหรับไฟล์ `.nx` หนึ่งไฟล์หรือสำหรับ package ของไดเรกทอรีปัจจุบัน และ `nexus new`, `get`, `list`, `doc` กับ `serve` สำหรับ package (หัวข้อที่ 2) การ build จะ optimize เสมอ เว้นแต่ใส่ `--quick` ให้ `build`, `run` หรือ `test` จึงไม่มี `--release`; `--quick` ใช้เวลา build เพียงเศษส่วนเดียว แต่โปรแกรมที่ได้ทำงานช้ากว่า ส่วนคำสั่งที่เสนอไว้ตอนแรก ซึ่ง `fmt`, `lint`, `bench` และ `profile` ไม่มีอยู่จริง และ `package add` กลายเป็น `nexus get`:

@@code@@

## 2. Package manager

สิ่งที่มีอยู่ อธิบายเป็นห้าขั้น (ดู `20-v0.1-scope.md` หัวข้อ "Packages"): package คือไดเรกทอรีที่มีไฟล์ `nexus.mod` ซึ่งบอก path ของ package, ไฟล์ main ของมัน และ package ที่มันต้องการ แต่ละตัวระบุเวอร์ชันหรือไดเรกทอรีที่มันอยู่ `import "path"` ระบุไฟล์ของ package ด้วย path ของ package เหมือนใน Go `nexus build`, `run`, `test` และ `check` ที่ไม่ระบุไฟล์จะทำงานกับ package ของไดเรกทอรีปัจจุบัน และ `nexus new <name>` สร้าง package ใหม่ `nexus get <path>` ดึง package ด้วย `git` จากที่อยู่ซึ่งก็คือ path ของมัน ที่ tag เช่น `v1.2.0` ลงใน cache บนเครื่อง และ `nexus.sum` เก็บ SHA-256 ของแต่ละเวอร์ชัน `nexus get` และ `nexus list` บอกว่า package ไหนมี block `unsafe` และโค้ด C `nexus doc` เขียนสิ่งที่ package ประกาศด้วย `pub` พร้อม comment ของมัน ออกมาเป็น Markdown หนึ่งหน้า `nexus serve` คือเว็บไซต์ที่แสดงเอกสารนั้นของ package ใดก็ได้ที่ถูกถามหา และเป็น proxy ที่ `nexus get` อ่านผ่าน `NEXUS_PROXY` มันเก็บสิ่งที่เคยดึงมาไว้

โปรแกรมหนึ่งมี package ได้เวอร์ชันเดียว: ถ้า package สองตัวต้องการ package ตัวที่สามคนละเวอร์ชัน `nexus get` จะปฏิเสธและบอกว่าเป็นตัวไหน สิ่งที่ไม่มี: วิธีใช้ทั้งสองเวอร์ชันหรือเลือกตัวที่สูงกว่า, การตรวจ sum ทุกครั้งที่ build, signature, การ audit dependency, บันทึก sum สาธารณะ และ `nexus serve` ที่มีคนเปิดให้ใช้จริง: ตัวโปรแกรมมีแล้ว แต่ยังไม่มีเครื่องที่มีชื่อเครื่องใดรันมันอยู่

การออกแบบเป็นแบบของ Go ไม่ใช่ registry กลาง: path ของ package คือที่อยู่ของ repository ของมัน เวอร์ชันคือ tag ของ repository นั้น `nexus.mod` ระบุเวอร์ชันต่างๆ และ `nexus.sum` เก็บ sum ของมัน ไม่ต้องมี server ส่วน proxy เป็นสิ่งที่ทีมหรือโปรเจกต์อาจเพิ่มเข้ามา

คุณสมบัติที่ต้องมี:
- semantic versioning
- lockfile
- checksum และ signature ของ package
- การ audit dependency
- build ที่ทำซ้ำได้ผลเดิม
- cache สำหรับใช้แบบ offline
- การรองรับ workspace/monorepo
- การเลือก platform และ feature
- ข้อมูลที่มาใน supply chain (provenance)

## 3. เครื่องมือสำหรับนักพัฒนา

- implementation ของ Language Server Protocol
- formatter
- linter และ static analyzer
- การเชื่อมกับ debugger
- profiler และการ export เป็น flamegraph
- ตัวสร้างเอกสาร
- ตัวรัน test
- benchmark harness
- package registry
- เครื่องมือช่วยย้ายโค้ด

## 4. การรองรับใน IDE

เริ่มจากการรองรับ LSP และ Debug Adapter Protocol ที่ไม่ผูกกับ editor ตัวใด ถ้าทรัพยากรจำกัดให้ทำการรองรับ VS Code ก่อน แต่หลีกเลี่ยงการฝังความหมายของภาษาตายตัวไว้ใน editor ตัวเดียว

## 5. ระบบ build

รองรับ incremental build, การ cache กราฟของ dependency, การ compile แบบขนาน, cross-compilation, build script ที่รันใน sandbox และผลลัพธ์ที่ทำซ้ำได้
