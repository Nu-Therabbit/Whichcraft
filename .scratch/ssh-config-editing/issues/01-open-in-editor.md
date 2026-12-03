# Open in editor สำหรับไฟล์ ssh config

Status: resolved
Type: task
Spec: [SSH config: Open in editor และเพิ่ม Host](../spec.md)

## Outcome

จากหน้า Git & SSH ผู้ใช้เปิดไฟล์ ssh config ที่เห็นอยู่ด้วย Notepad ได้ ทั้งจากแท็บ Config files และจากรายละเอียดของ host แล้วกลับมากด Refresh เพื่อเห็นค่าใหม่

User stories: 1, 2 พฤติกรรมตาม spec หัวข้อ "Open in editor" ticket นี้กำหนดเฉพาะขอบเขตของงาน

## Acceptance

- ทุกรายการ source ในแท็บ Config files ของ SSH มีปุ่ม Open in editor
- รายละเอียดของ host บอกไฟล์กับบรรทัดของทุกบล็อก `Host` ที่ประกาศชื่อนั้น พร้อมปุ่มของแต่ละไฟล์ host ที่มาจาก remote อย่างเดียวไม่มีบรรทัดประกาศ จึงไม่แสดงส่วนนี้
- Rust command ใหม่รับเฉพาะ id ของ inspection กับ source ใน inspection นั้น ปฏิเสธ source อื่นและ inspection ที่ไม่รู้จัก
- เปิดด้วย `notepad.exe` จาก path เต็มใน System32 ส่ง path เป็น argument เดียว ไม่ผ่าน shell และไม่อ่าน editor จาก config หรือ environment
- backend ปฏิเสธเมื่อแอปรันแบบ elevated ไม่ใช่แค่ปิดปุ่มใน UI
- มีข้อความที่มองเห็นได้ข้างปุ่มทั้งสองตำแหน่ง: การแก้ใน editor ไม่มี Preview และ Undo หรือเหตุผลที่ปุ่มถูกปิด
- ไม่เพิ่ม permission `open-path` และ `open_folder` ยังรับเฉพาะโฟลเดอร์
- เปิด Notepad ไม่สำเร็จต้องแสดงข้อผิดพลาดในหน้า
- Rust API test ใช้ process fake ตรวจโปรแกรมและ argument, การปฏิเสธ source นอก inspection และกรณี elevated ส่วน UI test เรียกปุ่มผ่าน role กับชื่อ
- ข้อความอยู่ใน `src/locales/configuration.en.json` และอัปเดต `docs/configuration.md`

## จุดในโค้ด (ตรวจเมื่อ 2026-12-03 ที่ c172554)

- `src/features/configuration/ConfigurationWorkspace.tsx`: `SourceFiles` (บรรทัด 24) ใช้ร่วมกับ Sources ฝั่ง Git (328) และ SSH files (433)
- `src/features/configuration/api.ts`: `SshHost` มีแค่ `name`, `values`, `unresolved` ยังไม่มีบรรทัดประกาศ ต้องเพิ่มทั้ง TS, Rust และ fake
- `src-tauri/src/whichcraft/adapters/win/process.rs:84`: `open_folder` เป็นตัวอย่างการเปิดโปรแกรม
- `src-tauri/src/commands/env.rs:83`: `is_elevated`
- Rust ตามชั้นของ ADR-0005 ส่วน Tauri command ทำแค่แปลงค่าและส่งต่อ

## ต้องใช้คน

ลองบนแอป Tauri จริงว่า Notepad เปิดไฟล์ถูกต้อง รวมถึง path ที่มีช่องว่างหรืออักษรไทย เมื่อ implement และ test ผ่านแล้วให้เปลี่ยนเป็น `ready-for-human`

## Not in this ticket

การเพิ่ม Host (02, 03), การเลือก editor อื่น และปุ่มในรายการ Sources ฝั่ง Git ถ้าต้องเพิ่มงานมากกว่าการใช้ component เดียวกัน

## Comments

- 2026-12-03: แตกจาก spec หลังผู้ใช้เลือกแบบ D
- 2026-12-03: implement แล้ว (ยังไม่ commit) command `configuration_open_source(inspection, source)` เปิด `System32\notepad.exe` ด้วย path เดียว ปฏิเสธ source นอก inspection และกรณี elevated ปุ่มใช้ component เดียวกันจึงมีในรายการ Sources ฝั่ง Git ด้วย
- ตรวจแล้ว: Rust API test (process fake), UI test, `docs/configuration.md` หัวข้อ Open in editor
- เหลือตรวจบนแอป Tauri จริง:
  - Notepad เปิดไฟล์ถูกต้องจากแท็บ Config files และจากรายละเอียด host
  - path ที่มีช่องว่างและอักษรไทย
  - รันแอปแบบ administrator แล้วปุ่มถูกปิดพร้อมเหตุผล
  - แก้ไฟล์ใน Notepad แล้ว Refresh เห็นค่าใหม่ และ plan เก่าถูกปฏิเสธ
- 2026-12-03: ผลบนแอป Tauri จริง, release build `--no-bundle` จาก worktree นี้ (ยังไม่ commit, `whichcraft.exe` SHA256 ขึ้นต้น `a138e751`)
  - ภาพหน้าจอจากผู้ใช้: ปุ่ม Open in editor และข้อความกำกับแสดงทั้งในแท็บ Config files และรายละเอียด host บรรทัดที่ประกาศถูกต้อง
  - ผู้ใช้รายงานว่าผ่าน: Notepad เปิดไฟล์ แก้แล้ว Refresh เห็นค่าใหม่ และโหมด administrator ปิดปุ่มพร้อมเหตุผล
  - ยังไม่มีผล: path ที่มีช่องว่างหรืออักษรไทย และ plan ที่สร้างก่อนแก้ถูกปฏิเสธ
- 2026-12-03: ผู้ใช้สั่งปิด ticket โดยยอมรับว่าไม่ได้ลองบนแอปจริงสองข้อ คือ path ที่มีช่องว่างหรืออักษรไทย และ plan ที่สร้างก่อนแก้ถูกปฏิเสธ
