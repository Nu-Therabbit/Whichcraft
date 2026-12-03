# SSH config: Open in editor และเพิ่ม Host

Status: ready-for-agent
Type: spec
Date: 2026-12-03
ต่อยอดจาก: [Git config and SSH workspaces](../git-ssh-config/spec.md), [ADR-0007](../../docs/adr/0007-native-git-authority-and-separate-config-journal.md)

## Problem Statement

หน้า Git & SSH แก้ได้เฉพาะ `IdentityFile` ที่มีอยู่แล้ว ผู้ใช้ที่ตั้ง `Host bitbucket.org` ไว้ แต่ไม่มี `Host github.com` จะเห็นว่าขาดอะไร แต่แก้จากแอปไม่ได้ repo ที่ต่อ GitHub ได้ก็อาศัย `core.sshCommand` ราย repo ส่วน repo อื่นและการ clone ใหม่จะได้ `Permission denied (publickey)` นอกจากนี้บรรทัดอื่นที่ฟอร์มไม่รองรับ ผู้ใช้ต้องหาไฟล์และเปิดเอง

## Solution

1. **Open in editor:** ในแท็บ Config files เปิดไฟล์ต้นทางใน text editor แล้วผู้ใช้กลับมากด Refresh
2. **Add Host:** ในแท็บ Hosts เพิ่มบล็อก `Host` ใหม่ลงใน user ssh config ผ่าน edit → preview → apply → readback → undo เดิม

ตัวแก้ไฟล์แบบพิมพ์อิสระในแอปยังอยู่นอกขอบเขต

## User Stories

1. ในฐานะนักพัฒนา ฉันอยากเปิดไฟล์ config ที่เห็นอยู่ใน editor ได้ทันที เพื่อแก้บรรทัดที่ฟอร์มไม่รองรับ
2. ฉันอยากรู้ว่าการแก้ใน editor ไม่มี Preview และ Undo ของ Whichcraft
3. ฉันอยากเพิ่ม Host สำหรับ GitHub โดยเลือกกุญแจที่มีอยู่ เพื่อให้ repo ที่ไม่ได้ตั้งค่าเองใช้กุญแจนั้น
4. ฉันอยากเห็น diff และตำแหน่งที่จะเขียนก่อน Apply
5. ฉันอยากรู้ว่าค่าไหนในบล็อกใหม่จะไม่มีผล เพราะบล็อกก่อนหน้าหรือคำสั่ง SSH ของ repo ชนะ
6. ฉันอยาก Undo บล็อกที่เพิ่งเพิ่ม โดยไม่ลบสิ่งที่โปรแกรมอื่นเขียนต่อท้าย
7. ฉันอยากให้แอปแนะนำ host ที่ remote ของฉันใช้ผ่าน SSH แต่ยังไม่มีบล็อก `Host`

## Implementation Decisions

### Open in editor

- ปุ่มอยู่ในแต่ละรายการของ `SourceFiles` (`src/features/configuration/ConfigurationWorkspace.tsx`) ใช้กับ SSH ก่อน และใช้ component เดียวกันกับรายการ Sources ฝั่ง Git ได้ถ้าไม่เพิ่มงานมาก
- รายละเอียดของ host ในแท็บ Hosts บอกไฟล์กับบรรทัดที่ประกาศ และมีปุ่มเดียวกันสำหรับไฟล์นั้น `SshHost` ตอนนี้ยังไม่มีข้อมูลบรรทัดประกาศ ต้องเพิ่ม host ที่มาจาก remote อย่างเดียวไม่มีบรรทัดประกาศ จึงไม่แสดงส่วนนี้
- เปิดด้วย Notepad จาก path เต็มใน System32 ผ่าน Rust command ใหม่ ไฟล์ ssh config ไม่มีนามสกุล จึงไม่พึ่ง file association
- command รับเฉพาะ id ของ inspection กับ source ที่อยู่ใน inspection นั้น ไม่รับ path อิสระจาก frontend และไม่เพิ่ม permission `open-path` ของ opener plugin `open_folder` ใน `adapters/win/process.rs` ยังรับเฉพาะโฟลเดอร์เหมือนเดิม
- ไม่ใช้ `core.editor`, `GIT_EDITOR`, `VISUAL` หรือ `EDITOR` ตามหลัก ADR-0007 ว่าแอปไม่รันสิ่งที่ config สั่ง
- source ที่ read-only ยังเปิดดูได้ Windows เป็นผู้ปฏิเสธการบันทึกเอง
- เมื่อ Whichcraft รันแบบ elevated ให้ปิดปุ่มพร้อมเหตุผล เพื่อไม่ให้เปิด editor ที่มีสิทธิ์ admin
- ข้างปุ่มทั้งสองตำแหน่งมีข้อความที่มองเห็นได้ (ไม่ใช่แค่ tooltip) ว่าการแก้ใน editor ไม่มี Preview และ Undo ของ Whichcraft หรือบอกเหตุผลที่ปุ่มถูกปิด แผนที่ค้างอยู่จะถูกปฏิเสธด้วยการตรวจ revision เดิม

### Add Host

- เป้าหมายมีไฟล์เดียว คือ user config ของ SSH client ที่เลือกอยู่ และต้อง writable ตามกฎเดิมใน `read_document` ถ้าไฟล์ยังไม่มี ให้ปิดปุ่มพร้อมเหตุผล (`publish_guarded` ใช้ `OPEN_EXISTING`)
- ฟิลด์:

| ฟิลด์ | บังคับ | กฎ |
| --- | --- | --- |
| Host | ใช่ | ชื่อเดียวหรือหลายชื่อคั่นด้วยช่องว่าง ไม่รับ `*`, `?`, `!` |
| HostName, User | ไม่ | ค่าเดียว ไม่มีช่องว่าง |
| Port | ไม่ | 1–65535 |
| IdentityFile | ใช่ | ไฟล์ที่มีอยู่ เลือกจากรายการ Keys หรือ dialog ไม่รับ `%` และ `${` |
| IdentitiesOnly | ใช่ | ค่าเริ่มต้น `yes` |

- ทุกค่าไม่รับ `"`, ขึ้นบรรทัดใหม่, NUL และ `#` ที่ต้นค่า `IdentityFile` เขียนในเครื่องหมายคำพูดเหมือน flow แก้ค่าเดิม ตรวจกฎทั้งหมดที่ backend
- ไม่อ่านเนื้อหา private key
- ชื่อ Host ที่ตรงตัวกับที่มีอยู่แล้วในไฟล์ใด ให้ปฏิเสธและบอกไฟล์ต้นทาง ตัดสินจากบรรทัด `Host` เท่านั้น ไม่ใช้รายการ host ของ inspection ซึ่งรวมชื่อจาก remote
- **ตำแหน่ง:** SSH ใช้ค่าแรกที่พบ จึงแทรกก่อนบล็อกแรกที่เป็น `Match` หรือ `Host` ที่มี wildcard โดยแทรกก่อนบรรทัด comment ที่ติดอยู่เหนือบล็อกนั้น ถ้าไม่มีให้ต่อท้ายไฟล์
- รักษา BOM, line ending ที่ไฟล์ใช้ และ ACL ผลหลังแทรกต้องยัง parse เป็น editable
- **Preview** แสดง diff, path และเลขบรรทัด และเตือนเมื่อ:
  - บรรทัด global, บล็อกก่อนหน้า หรือ Include ให้ค่า `HostName`, `User`, `Port` หรือ `IdentitiesOnly` กับชื่อนี้อยู่แล้ว
  - มี `IdentityFile` ที่ถูกลองก่อนกุญแจใหม่
  - มี `Match` ที่ประเมินแบบ static ไม่ได้ ให้ระบุว่า unresolved
  - repository ที่เลือกมีคำสั่ง SSH ที่กำหนด `-i` หรือ `-F` เอง
- Preview และ Apply ไม่รัน `ssh -G` และไม่เชื่อมต่อเซิร์ฟเวอร์ ข้อความสำเร็จต้องไม่อ้างว่า authentication ผ่าน
- เพิ่ม intent ใหม่ใน `ConfigurationIntent` ทั้ง TS และ Rust ใช้ plan, journal, recovery และ Undo เดิม
- **Undo** ลบเฉพาะบล็อกที่เพิ่ม เมื่อข้อความยังตรงและพบครั้งเดียว และบรรทัดถัดไปที่ไม่ใช่บรรทัดว่างหรือ comment เป็น `Host`, `Match` หรือจบไฟล์ ถ้ามีคนเพิ่ม directive ต่อท้ายบล็อก ให้หยุดเป็น Undo conflict เพราะการลบจะย้ายบรรทัดนั้นไปอยู่ในบล็อกก่อนหน้า

### รูปแบบฟอร์มและปุ่มเติมค่า

- ปุ่ม Add host อยู่ที่หัวแผง Hosts ฟอร์มแสดงแทนแผงรายละเอียดของ host โดยรายการยังอยู่ กด Cancel หรือเลือก host ในรายการเพื่อปิด
- ฟอร์มเดียว เปิดทุกฟิลด์พร้อมกัน ไม่แบ่งเป็นขั้น IdentityFile เลือกจากรายการ Keys หรือ dialog เมื่อกด Preview จึงเปิด dialog ตรวจการเปลี่ยนแปลง
- หลัง Apply เลือก host ใหม่ในรายการ หลัง Undo กลับไปเลือกและไฮไลต์ host แรก
- เหนือฟิลด์มีปุ่มเติมค่าสองกลุ่ม คือคำแนะนำจาก remote และบริการตายตัว GitHub, GitLab, Bitbucket (Host และ User `git`) ไม่ต้องมีปุ่ม Custom เพราะพิมพ์ในฟอร์มได้เลย
- ปุ่มเติมค่าต้องดูออกว่ากดได้: มีขอบและพื้นที่เห็นชัด ปุ่มที่ถูกปิดใช้เส้นประ (class `accent-selection` ลบขอบของปุ่ม `secondary` จึงต้องใส่ขอบกลับ)
- กดปุ่มแล้วแทนค่า Host, HostName, User และ Port โดยคง IdentityFile และ IdentitiesOnly ที่เลือกไว้
- คำแนะนำจาก remote: backend คำนวณจาก `remote.<name>.url` ใน Git inspection ชุดเดียวกับที่ใช้สร้างรายการ host พร้อมชื่อ remote อ่านเฉพาะค่า `url` (มีหลายค่าก็พิจารณาทุกค่า) ส่วน `pushurl` อยู่นอกขอบเขต ถ้าไม่ได้เลือก repository และไม่มี remote ใน config อื่น จะเหลือเฉพาะบริการตายตัว
- รับเฉพาะ URL แบบ SSH คือ `ssh://`, `git+ssh://`, `ssh+git://` หรือรูปแบบ scp `[user@]host:path` ไม่รับ host แบบ IPv6 ในวงเล็บเหลี่ยม ไม่รับ `http(s)://`, `git://`, `file://`, path ในเครื่อง (รวมอักษรไดรฟ์) และค่าที่ถูก redact ฟังก์ชัน `remote_host` ใน `configuration_ssh.rs` รับทุก scheme จึงต้องตรวจชนิด URL แยก โดยไม่เปลี่ยนรายการ host เดิม
- URL ที่ตรง prefix ของ `url.<base>.insteadOf` ไม่นำมาแนะนำ เพราะปลายทางจริงอาจต่างจากข้อความใน remote ผลที่ยอมรับคือ remote แบบ HTTPS ที่ถูกเขียนใหม่เป็น SSH จะไม่ได้คำแนะนำ ส่วน `pushInsteadOf` ไม่นำมาคิด
- เติม Host จาก URL เติม User เมื่อ URL ระบุ และเติม Port เมื่อ URL แบบมี scheme (`ssh://` และสองรูปแบบข้างต้น) ระบุ
- เทียบและเติม host จาก remote ตามตัวพิมพ์เดิมใน URL เพราะ OpenSSH จับคู่บรรทัด `Host` กับชื่อปลายทางที่พิมพ์แบบแยกตัวพิมพ์ มีเพียง `hostname` ที่ได้ผลลัพธ์ที่ถูกแปลงเป็นตัวพิมพ์เล็ก (ยืนยันด้วย `ssh -G` ตอน implement ดู Comments ใน ticket 02)
- หลาย remote บน host เดียวกันที่ User หรือ Port ไม่ตรงกัน ให้เว้นฟิลด์นั้นว่าง การเลือกค่าของ remote หนึ่งอาจทำให้อีก remote ต่อไม่ได้
- หนึ่งปุ่มต่อ host ถ้าตรงกับบริการตายตัว ให้แสดงเฉพาะปุ่มจาก remote
- host ที่มีชื่อตรงตัวในบรรทัด `Host` แล้ว ไม่ขึ้นเป็นคำแนะนำ ส่วนปุ่มบริการตายตัวของ host นั้นถูกปิดพร้อมข้อความ "already configured"
- host ที่ไม่ผ่านกฎของฟิลด์ Host ไม่แสดง
- ไม่ติดต่อเซิร์ฟเวอร์ และไม่อ่าน `known_hosts`

### ข้อความและเอกสาร

- ข้อความใหม่อยู่ใน `src/locales/configuration.en.json`
- อัปเดตตาราง Supported changes ใน `docs/configuration.md` และประโยคที่บอกว่าฟอร์มไม่แก้ไฟล์ทั่วไป
- ข้อ Out of Scope เรื่องการสร้าง SSH block ใน spec เดิมถูกแทนด้วย spec นี้ เฉพาะการเพิ่ม `Host`

## Testing Decisions

- **Rust API tests** (`configuration_tests.rs`): ตำแหน่งแทรกทุกกรณี (ไม่มีบล็อก, มี `Host *`, มี `Match`, comment เหนือบล็อก, ไม่มี newline ท้ายไฟล์), CRLF และ BOM, ชื่อซ้ำ, ค่าต้องห้าม, คำเตือนแต่ละแบบ, source read-only หรือไม่มีไฟล์, stale plan, Undo สำเร็จ, Undo conflict เมื่อมีบรรทัดต่อท้าย และ Open ที่ปฏิเสธ source นอก inspection
- คำแนะนำจาก remote: SSH ทั้งสองรูปแบบ, HTTPS และ path ในเครื่องถูกตัดออก, `insteadOf`, host ซ้ำหลาย remote และ host ที่ประกาศแล้ว
- ใช้ process fake ตรวจว่า Open เรียก Notepad ด้วย path ของ source เท่านั้น
- **UI test** (`configurationWorkspace.test.tsx`): กรอกฟอร์ม → preview → apply → undo, ปุ่มที่ถูกปิดพร้อมเหตุผล และการเรียก Open ผ่าน role กับชื่อ
- ยืนยันกับ native `ssh -G` ได้เฉพาะกับ fixture ที่ควบคุมเองและไม่มีเงื่อนไขที่รันคำสั่ง
- **ต้องใช้คน:** ลองบนแอป Tauri จริงว่า ssh ยังรับไฟล์หลัง Apply และ Undo และ Notepad เปิดไฟล์ถูกต้อง

## Out of Scope

- ตัวแก้ข้อความอิสระในแอป และการเลือก editor อื่น
- แก้หรือลบ `Host` ที่มีอยู่ เปลี่ยนลำดับบล็อก และ directive อื่นนอกตาราง
- สร้างไฟล์ config, สร้างกุญแจ, จัดการ ssh-agent
- เขียน system config หรือไฟล์ที่ Include
- ทดสอบการเชื่อมต่อ และแก้ `known_hosts`

## ข้อที่ยืนยันแล้ว (2026-12-03)

ผู้ใช้เลือกแบบ D และสั่งแตก ticket หลังได้รับสามข้อนี้ให้ยืนยันพร้อมกัน

1. ใช้ Notepad ตายตัว ยังไม่ให้เลือก editor
2. ปิดปุ่ม Open in editor เมื่อแอปรันแบบ elevated
3. ตำแหน่งแทรกตามที่เขียนใน Add Host

## Tickets

1. [01 Open in editor](issues/01-open-in-editor.md)
2. [02 Add Host: backend](issues/02-add-host-backend.md)
3. [03 Add Host: ฟอร์มและเอกสาร](issues/03-add-host-form.md) (ติด 01 และ 02)

## Prototype

[prototype/](prototype/) รันด้วย `npm run prototype:ssh-config` สลับด้วย `?variant=A|B|C|D` เป็นโค้ดทิ้ง ข้อมูลอยู่ในหน่วยความจำ ห้ามคัดลอก `model.ts` ไปเป็น backend เพราะไม่รักษา BOM กับ line ending และไม่ได้จำลองกฎย่อยของคำแนะนำจาก remote

**ผล (2026-12-03):** เลือกแบบ D

- จาก A: ปุ่ม Add host ในแผง Hosts, ฟอร์มเดียวแทนแผงรายละเอียด, Preview เป็น dialog, Open in editor ในแท็บ Config files
- จาก B: บริการสำเร็จรูป (ย่อเป็นปุ่มเติมค่า) และรายละเอียด host ที่บอกไฟล์กับบรรทัดพร้อมปุ่ม Open in editor
- ที่ผู้ใช้ปรับเพิ่ม: ไม่แบ่ง step, มีคำแนะนำจาก remote แบบ SSH, ปุ่มเติมค่าต้องดูออกว่ากดได้
- ไม่เลือก: การแบ่ง 3 ขั้นของ B และการแสดงไฟล์สดของ C

ยังไม่ได้เก็บ prototype ลง branch แยก ตอนนี้เป็นไฟล์ที่ยังไม่ commit ใน `.scratch/ssh-config-editing/prototype/` และ script ใน `package.json` เป็นของ prototype ห้ามรวมเข้า main พร้อมงานจริง
