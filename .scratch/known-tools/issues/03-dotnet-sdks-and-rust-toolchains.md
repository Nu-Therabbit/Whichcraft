# 03: แสดง .NET SDK และ toolchain ของ Rust

Status: resolved
Type: task
Blocked by: 02
Spec: [Known tools](../spec.md) — กรณีพิเศษ: Rust และ .NET

## Outcome

แถว .NET แสดง SDK ทุกตัว และแถว Rust แสดงทุก toolchain พร้อมตัว default โดยไม่ทำให้ rustup ดาวน์โหลดอะไร

## ต้องพิสูจน์ก่อนเขียนโค้ด

หาวิธีรู้ว่า rustup เป็น 1.28.1 ขึ้นไปโดยไม่ทำให้รุ่นเก่าดาวน์โหลด บันทึกคำตอบใน Comments ถ้าไม่มีวิธีที่ยืนยันได้ ให้ใช้ทางสำรองข้างล่างกับทุกกรณีที่ไม่แน่ใจ

## Acceptance

**.NET**

- [x] อ่านจาก `dotnet --list-sdks` และแสดงตัวสูงสุดรวม prerelease เป็นตัวหลัก เรียงตามกฎเวอร์ชัน ไม่ใช่ตามตัวอักษร
- [x] ถ้ามีแต่ runtime ให้บอกว่าไม่มี SDK
- [x] บอกว่า `global.json` ของโปรเจกต์อาจเลือก SDK อื่น

**Rust**

- [x] ไม่รัน proxy ใน `.cargo\bin` ยกเว้น `rustup.exe` เอง และทุกครั้งที่รัน rustup มี `RUSTUP_AUTO_INSTALL=0` มี test ยืนยันทั้งสองข้อ
- [x] อ่านชื่อ พาธ `active` และ `default` จาก `rustup toolchain list -v` และเวอร์ชันจาก `<พาธของ toolchain>\bin\rustc.exe`
- [x] ถ้า `active` ต่างจาก `default` ให้แสดงว่า `RUSTUP_TOOLCHAIN` ชนะ ถ้าไม่มีตัวไหน `active` ให้บอกว่า toolchain ที่ระบุไม่ได้ติดตั้ง
- [x] ทางสำรองสำหรับ rustup รุ่นเก่าหรือไม่ทราบรุ่น: แสดงชื่อโฟลเดอร์ใน `RUSTUP_HOME\toolchains` หรือ `~\.rustup\toolchains` และบอกว่าไม่ทราบ default
- [x] custom toolchain ที่เป็น link แสดงได้ และ toolchain ที่ไม่มี `rustc.exe` ไม่ทำให้แถวหาย
- [x] Rust ที่ไม่ได้มาจาก rustup แสดงเวอร์ชันตามกฎของ 02
- [x] บอกว่าโปรเจกต์อาจใช้ toolchain อื่นผ่าน `+toolchain`, `rustup override` หรือ `rust-toolchain.toml`

## Not in this ticket

การสั่ง `rustup default` หรือติดตั้ง toolchain

## Comments

- 2026-12-22 คำตอบของข้อที่ต้องพิสูจน์: ใช้ `rustup --version` โดยตั้ง `RUSTUP_TOOLCHAIN=whichcraft-version-check` และ `RUSTUP_AUTO_INSTALL=0`
  - `--version` ของรุ่น 1.23 ถึง 1.27 เรียก `find_or_install_override_toolchain_or_default` ซึ่งติดตั้ง toolchain ทางการที่ขาดได้ จึงถามตรง ๆ ไม่ได้
  - ในซอร์สของ 1.23.1, 1.26.0 และ 1.27.1 `RUSTUP_TOOLCHAIN` ถูกเช็กก่อน override, `rust-toolchain.toml` และ default และชื่อที่ไม่ใช่ของทางการคืน error ว่าไม่ได้ติดตั้งก่อนถึงขั้นดาวน์โหลด
  - ลองจริงกับ 1.29.4: ได้เวอร์ชัน และรายชื่อ toolchain ไม่เปลี่ยน ส่วนรุ่นเก่ายืนยันจากซอร์สเท่านั้น
- ถ้าตอบเก่ากว่า 1.28.1 หรืออ่านไม่ออก ใช้ทางสำรอง
- 2026-12-22 `RUSTUP_TOOLCHAIN` เป็นโฟลเดอร์ของ toolchain ได้ (`LocalToolchainName::Path` ใน `src/config.rs`) กรณีนี้อ่านเวอร์ชันจาก `rustc.exe` ในโฟลเดอร์นั้น เพราะไม่อยู่ในรายชื่อของ rustup
- `rustc.exe` ที่รันตรงก็ได้ตัวแปรสองตัวเดียวกัน เผื่อเป็น proxy ที่ดูไม่ออก
- ตรวจแล้ว: Rust 434 test, หน้าจอ 674 test และแอปที่ build แล้วบนเครื่องนี้แสดง Rust 1.100.1 (`stable`, default) กับ 1.99.1 และ .NET SDK 10.0.405 reviewer ให้ PASS
- ยังไม่แก้: compiler ของแต่ละ toolchain รันทีละตัว ถ้าหลายตัวค้าง ทุกแถวรอเวอร์ชันนานขึ้น ตัวละไม่เกิน 5 วินาที
