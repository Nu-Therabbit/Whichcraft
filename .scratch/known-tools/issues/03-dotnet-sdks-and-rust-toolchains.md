# 03: แสดง .NET SDK และ toolchain ของ Rust

Status: ready-for-agent
Type: task
Blocked by: 02
Spec: [Known tools](../spec.md) — กรณีพิเศษ: Rust และ .NET

## Outcome

แถว .NET แสดง SDK ทุกตัว และแถว Rust แสดงทุก toolchain พร้อมตัว default โดยไม่ทำให้ rustup ดาวน์โหลดอะไร

## ต้องพิสูจน์ก่อนเขียนโค้ด

หาวิธีรู้ว่า rustup เป็น 1.28.1 ขึ้นไปโดยไม่ทำให้รุ่นเก่าดาวน์โหลด บันทึกคำตอบใน Comments ถ้าไม่มีวิธีที่ยืนยันได้ ให้ใช้ทางสำรองข้างล่างกับทุกกรณีที่ไม่แน่ใจ

## Acceptance

**.NET**

- [ ] อ่านจาก `dotnet --list-sdks` และแสดงตัวสูงสุดรวม prerelease เป็นตัวหลัก เรียงตามกฎเวอร์ชัน ไม่ใช่ตามตัวอักษร
- [ ] ถ้ามีแต่ runtime ให้บอกว่าไม่มี SDK
- [ ] บอกว่า `global.json` ของโปรเจกต์อาจเลือก SDK อื่น

**Rust**

- [ ] ไม่รัน proxy ใน `.cargo\bin` ยกเว้น `rustup.exe` เอง และทุกครั้งที่รัน rustup มี `RUSTUP_AUTO_INSTALL=0` มี test ยืนยันทั้งสองข้อ
- [ ] อ่านชื่อ พาธ `active` และ `default` จาก `rustup toolchain list -v` และเวอร์ชันจาก `<พาธของ toolchain>\bin\rustc.exe`
- [ ] ถ้า `active` ต่างจาก `default` ให้แสดงว่า `RUSTUP_TOOLCHAIN` ชนะ ถ้าไม่มีตัวไหน `active` ให้บอกว่า toolchain ที่ระบุไม่ได้ติดตั้ง
- [ ] ทางสำรองสำหรับ rustup รุ่นเก่าหรือไม่ทราบรุ่น: แสดงชื่อโฟลเดอร์ใน `RUSTUP_HOME\toolchains` หรือ `~\.rustup\toolchains` และบอกว่าไม่ทราบ default
- [ ] custom toolchain ที่เป็น link แสดงได้ และ toolchain ที่ไม่มี `rustc.exe` ไม่ทำให้แถวหาย
- [ ] Rust ที่ไม่ได้มาจาก rustup แสดงเวอร์ชันตามกฎของ 02
- [ ] บอกว่าโปรเจกต์อาจใช้ toolchain อื่นผ่าน `+toolchain`, `rustup override` หรือ `rust-toolchain.toml`

## Not in this ticket

การสั่ง `rustup default` หรือติดตั้ง toolchain
