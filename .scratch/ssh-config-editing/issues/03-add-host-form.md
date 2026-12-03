# Add Host: ฟอร์ม Preview และเอกสาร

Status: resolved
Type: task
Blocked by: 01, 02
Spec: [SSH config: Open in editor และเพิ่ม Host](../spec.md)

## Outcome

ผู้ใช้เพิ่ม `Host` จากแท็บ Hosts ได้ครบตั้งแต่กรอก ดู Preview, Apply จนถึง Undo ตาม layout แบบ D

User stories: 3–7 ฝั่ง UI พฤติกรรมตาม spec หัวข้อ "รูปแบบฟอร์มและปุ่มเติมค่า" ส่วนติด 01 เพราะแก้ `ConfigurationWorkspace.tsx` ส่วนเดียวกัน

## Acceptance

- ปุ่ม Add host อยู่ที่หัวแผง Hosts ถูกปิดพร้อมเหตุผลที่มองเห็นได้เมื่อไฟล์ไม่มีหรือเขียนไม่ได้
- ฟอร์มเดียวเปิดทุกฟิลด์ แทนแผงรายละเอียด ไม่แบ่งเป็นขั้น กด Cancel หรือเลือก host ในรายการเพื่อปิด
- IdentityFile เลือกจากรายการ Keys หรือ dialog เลือกไฟล์
- ปุ่มเติมค่าสองกลุ่ม (remote และบริการ) แทนค่า Host, HostName, User, Port โดยคง IdentityFile กับ IdentitiesOnly ดูออกว่ากดได้ ปุ่มที่เลือกอยู่มีขอบสี accent ปุ่มที่ถูกปิดใช้เส้นประพร้อมข้อความ "already configured"
- ข้อผิดพลาดของฟิลด์แสดงที่ฟิลด์ ค่าที่กรอกไม่หายเมื่อสลับแท็บย่อย
- Preview เป็น dialog แสดง diff, path, ช่วงบรรทัด และคำเตือนจาก backend ข้อความไม่อ้างว่า authentication ผ่าน
- Apply แล้วเลือก host ใหม่ในรายการ Undo สำเร็จกลับไปเลือกและไฮไลต์ host แรก Undo conflict แสดงสาเหตุจาก backend
- ใช้ได้ด้วยคีย์บอร์ด และดูได้ทั้งธีมมืด ธีมสว่าง หน้าต่างแคบ
- UI test ใน `configurationWorkspace.test.tsx`: กรอก → preview → apply → undo, ปุ่มเติมค่า และปุ่มที่ถูกปิดพร้อมเหตุผล
- ข้อความอยู่ใน `src/locales/configuration.en.json`; อัปเดตตาราง Supported changes และประโยคเรื่องการแก้ไฟล์ทั่วไปใน `docs/configuration.md`

## อ้างอิง

[prototype](../prototype/) แบบ D (`npm run prototype:ssh-config`) เป็นแบบของ layout ใช้ component จริง `Button`, `Modal`, `TextInput` โค้ดเป็นของทิ้ง เขียนใหม่ในงานจริง และอย่านำ script `prototype:ssh-config` ใน `package.json` เข้า main

## ต้องใช้คน

ลองบนแอป Tauri จริง: Apply แล้ว ssh ยังรับไฟล์ และ Undo คืนไฟล์เดิม ใช้ไฟล์ที่สำรองไว้ เมื่อ implement และ test ผ่านแล้วให้เปลี่ยนเป็น `ready-for-human`

## Not in this ticket

กฎ backend (02), การแก้หรือลบ Host ที่มีอยู่ และตัวแก้ไฟล์แบบพิมพ์อิสระ

## Comments

- 2026-12-03: แตกจาก spec หลังผู้ใช้เลือกแบบ D
- 2026-12-03: implement แล้ว (ยังไม่ commit) ฟอร์มใน `AddHostForm.tsx` ตาม layout D ข้อความใน locales และ `docs/configuration.md`
- ที่ทำเพิ่มจาก spec: ค่าที่กรอกในฟอร์ม Add host ไม่หายเมื่อกด Refresh (เช่นหลังแผนถูกปฏิเสธเพราะไฟล์เปลี่ยน)
- ตรวจแล้ว: UI test ใน `configurationWorkspace.test.tsx`; ดูใน Storybook ทั้งธีมมืด ธีมสว่าง กว้าง 640px และ Escape, Enter, Tab ในฟอร์มกับ dialog; ยังไม่ได้รัน Storybook test project (ไม่มี Playwright browser ในเครื่อง)
- เหลือตรวจบนแอป Tauri จริง ใช้ไฟล์ที่สำรองไว้:
  - Add host → Preview → Apply แล้ว `ssh` ยังรับไฟล์ และเห็น host ใหม่ถูกเลือก
  - Undo คืนไฟล์เดิมทุก byte และกลับไปเลือก host แรก
  - Choose key file เปิด dialog และ path ที่ได้ใช้เขียนได้
  - ปุ่มเติมค่าจาก remote ของ repository จริง
- 2026-12-03: หลัง review ค่าที่กรอกยังอยู่เมื่อ Apply ล้มเหลว
- 2026-12-03: ผลบนแอป Tauri จริง, release build `--no-bundle` จาก worktree นี้ (ยังไม่ commit, `whichcraft.exe` SHA256 ขึ้นต้น `a138e751`)
  - Add host เพิ่มบล็อก `github.com` ต่อท้าย โดยบล็อกเดิมยังอยู่ (ภาพหน้าจอจากผู้ใช้)
  - `ssh -G github.com` ของ Git และ Windows OpenSSH อ่านได้ค่าตรงกัน และ `ssh -T git@github.com` ที่ผู้ใช้รันยืนยันตัวตนสำเร็จ
  - ผู้ใช้รายงานว่า Undo ผ่าน
  - ไม่ได้รายงานแยก: dialog Choose key file และปุ่มเติมค่าจาก remote ของ repository จริง
