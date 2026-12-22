# 04: บอกผู้ดูแลของแต่ละเครื่องมือ

Status: ready-for-agent
Type: task
Blocked by: 01
Spec: [Known tools](../spec.md) — ผู้ดูแล

## Outcome

แต่ละแถวบอกว่าใครดูแลเครื่องมือนั้น หรือบอกว่าไม่ทราบ ทำพร้อม 02 และ 03 ได้ถ้าไม่แก้ไฟล์เดียวกัน

## Acceptance

- [ ] ตัดสินตามลำดับเจ็ดข้อใน spec และหยุดที่ข้อแรกที่ตรง: Whichcraft, rustup, Scoop, Chocolatey, winget, ตัวติดตั้งของ .NET, รายการถอนการติดตั้งอื่น
- [ ] winget ตัดสินจาก `WinGetSourceIdentifier` มี test ที่ย้ายโฟลเดอร์แพ็กเกจไปที่อื่น
- [ ] .NET อ่าน `InstallLocation` จาก registry มุมมอง 32-bit
- [ ] ถ้าหลายรายการถอนการติดตั้งครอบไฟล์เดียวกัน ใช้โฟลเดอร์ที่ลึกที่สุด Perl ขึ้นว่า Git for Windows และ kubectl ขึ้นว่า Docker Desktop
- [ ] ลองวิธีหาโฟลเดอร์ MSI เดิมกับ GitHub CLI ถ้าหาไม่ได้ ให้แสดงว่าไม่ทราบ และบันทึกผลใน Comments
- [ ] shim ของ Scoop แสดงปลายทางจากไฟล์ `.shim` ถ้าไฟล์เสียให้แสดงตัว shim
- [ ] `SCOOP`, `SCOOP_GLOBAL` และ `ChocolateyInstall` ที่ตั้งไว้เองมีผล
- [ ] ไม่มีหลักฐานให้แสดงว่าไม่ทราบ ไม่เดาจากชื่อไฟล์
- [ ] ข้อมูลใหม่ใน `InstallerCatalog` ไม่เปลี่ยนชนิดตัวติดตั้งและวิธีถอนของเครื่องมือหกตัวเดิม
- [ ] ข้อความใหม่ครบหกภาษา

## Not in this ticket

ปุ่มอัปเดตหรือถอนผ่านผู้ดูแล
