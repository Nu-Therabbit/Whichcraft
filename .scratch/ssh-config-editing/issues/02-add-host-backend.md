# Add Host: contract และ backend

Status: resolved
Type: task
Spec: [SSH config: Open in editor และเพิ่ม Host](../spec.md)

## Outcome

service ของ configuration เพิ่มบล็อก `Host` ใหม่ลงใน user ssh config ได้ผ่าน plan → apply → readback → undo เดิม และ SSH inspection ส่งคำแนะนำ host จาก remote แบบ SSH มาด้วย ยังไม่มีฟอร์มใน UI (ticket 03)

User stories: 3–7 ฝั่ง backend พฤติกรรมตาม spec หัวข้อ "Add Host" และส่วนคำแนะนำจาก remote ใน "รูปแบบฟอร์มและปุ่มเติมค่า"

## Acceptance

- intent ใหม่ใน `ConfigurationIntent` ทั้ง TS และ Rust พร้อม fake ใช้ plan, journal, recovery และ Undo เดิม
- กฎของทุกฟิลด์ตามตารางใน spec ตรวจที่ backend ไม่อ่านเนื้อหา private key
- เขียนได้ไฟล์เดียว คือ user config ของ client ที่เลือก ต้องมีอยู่และ writable บอกเหตุผลเมื่อทำไม่ได้ เพื่อให้ UI ใช้ปิดปุ่ม
- ปฏิเสธชื่อที่มีบรรทัด `Host` ประกาศตรงตัวอยู่แล้วในไฟล์ใดก็ตาม และบอกไฟล์ต้นทาง ห้ามใช้รายการ `hosts` ของ inspection ตัดสิน เพราะรายการนั้นรวมชื่อที่มาจาก remote
- ตำแหน่งแทรก, BOM, line ending และ ACL ตาม spec ผลหลังแทรกต้อง parse เป็น editable
- plan ให้ข้อมูลพอสำหรับ Preview: path, ก่อนและหลัง, ช่วงบรรทัดของบล็อกใหม่ และคำเตือนครบสี่แบบตาม spec
- plan และ apply ไม่รัน `ssh -G` และไม่เชื่อมต่อเซิร์ฟเวอร์
- Undo ลบเฉพาะบล็อกที่เพิ่มตามเงื่อนไขใน spec มีบรรทัดต่อท้ายบล็อกต้องเป็น Undo conflict โดยไม่เขียนอะไร
- คำแนะนำจาก remote ตามกฎทุกข้อใน spec พร้อมชื่อ remote โดยรายการ host เดิมไม่เปลี่ยนพฤติกรรม
- ยืนยันการแปลง host เป็นตัวพิมพ์เล็กด้วย `ssh -G` บน fixture ที่ควบคุมเองและไม่มีเงื่อนไขที่รันคำสั่ง ถ้าผลไม่ตรงกับ spec ให้แก้ spec และบันทึกใน Comments
- Rust API tests ตาม "Testing Decisions" ของ spec

## จุดในโค้ด (ตรวจเมื่อ 2026-12-03 ที่ c172554)

- `src/features/configuration/api.ts:95`: `ConfigurationIntent`; `ConfigurationPlan` ยังไม่มีช่วงบรรทัด; `SshInspection` ยังไม่มีคำแนะนำ
- `src-tauri/src/whichcraft/domain/configuration.rs:126`: `ConfigurationIntent`
- `src-tauri/src/whichcraft/application/configuration_edits.rs`: plan (เริ่มราว 147), apply, undo และ `span_patch`
- `src-tauri/src/whichcraft/application/configuration.rs:423`: `read_document` (กฎ writable)
- `src-tauri/src/whichcraft/application/configuration_ssh.rs`: รายการ host จาก remote (ราว 180), `evaluate_ssh`, `remote_host` (ราว 587) ซึ่งรับทุก scheme
- `src-tauri/src/whichcraft/adapters/configuration.rs:364`: `publish_guarded` ใช้ `OPEN_EXISTING`
- `src-tauri/src/whichcraft/domain/configuration_secrets.rs`: URL ที่ถูก redact ไม่นำมาแนะนำ

## ระวัง

[prototype](../prototype/) ใช้ดูพฤติกรรมได้ แต่ `model.ts` ไม่รักษา BOM กับ line ending และไม่ได้จำลองกฎย่อยของคำแนะนำ ห้ามถือเป็นต้นแบบของ backend

## Not in this ticket

ฟอร์มและเอกสารผู้ใช้ (03), Open in editor (01), แก้หรือลบ Host ที่มีอยู่, สร้างไฟล์ config หรือกุญแจ

## Comments

- 2026-12-03: แตกจาก spec หลังผู้ใช้เลือกแบบ D
- 2026-12-03: implement แล้ว (ยังไม่ commit) intent `addSshHost`, กฎใน `domain/ssh_host.rs`, plan/apply/undo ผ่าน journal เดิม และ `ssh.addHost` กับ `ssh.remoteSuggestions` ใน inspection
- **แก้ spec:** ยืนยันด้วย `ssh -G -F` บน fixture (Windows OpenSSH 9.5p2 และ Git OpenSSH 10.6p1) ว่าบรรทัด `Host` จับคู่กับชื่อปลายทางแบบแยกตัวพิมพ์ มีเพียง `hostname` ผลลัพธ์ที่เป็นตัวพิมพ์เล็ก จึงเลิกกฎแปลงเป็นตัวพิมพ์เล็กและคงตัวพิมพ์ตาม remote มี native test คุมไว้
- เข้มกว่า spec: Host, HostName, User ไม่รับ `'` และ control character (`'` ที่ไม่ปิดทำให้ ssh ปฏิเสธทั้งไฟล์); ค่าที่อ่านกลับด้วย parser ของแอปไม่ตรงถูกปฏิเสธ; IdentityFile ต้องเป็น path เต็มหรือขึ้นต้น `~/`; UNC เขียนด้วย `/` เพราะ `\\` ในเครื่องหมายคำพูดถูกยุบเหลือตัวเดียว
- URL `ssh+git://user@host` และ `git+ssh://user@host` ถูก redact โดยกฎเดิม (เก็บ user ไว้เฉพาะ `ssh://`) จึงไม่ถูกแนะนำ
- พบระหว่างทำ แต่ไม่ได้แก้ (นอก ticket): static inspection จับคู่ `Host` แบบไม่แยกตัวพิมพ์ และสถานะ `Host` ไหลออกจากไฟล์ที่ Include; path ของ `Include` ในเครื่องหมายคำพูดที่มีช่องว่างถูกตัดแยก
- เหลือตรวจบนแอป Tauri จริง (รวมกับ ticket 03)
- 2026-12-03: หลัง review ปฏิเสธค่าที่มี `\\` หรือ `\'` เพิ่ม เพราะ OpenSSH อ่านเหลืออักษรตัวหลัง; native test รันกับ client ตัวแรกที่ `where.exe ssh.exe` พบ
- 2026-12-03: review ที่ยังไม่แก้: คำเตือนคำสั่ง SSH ตรวจเฉพาะ `-i` และ `-F` ตาม spec ไม่รวม `-o IdentityFile=...`; HostName และ User รับอักขระของ shell ซึ่งมีผลถ้ามี `ProxyCommand` ใช้ `%h`
- 2026-12-03: ใช้งานผ่าน UI บนแอป Tauri จริงแล้ว ดูผลใน ticket 03
