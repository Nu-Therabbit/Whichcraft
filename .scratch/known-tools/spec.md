# Known tools: show the other developer tools on this computer

Status: ready-for-agent
Date: 2026-12-22

ผู้ใช้ยืนยันขอบเขตแล้ว งานแบ่งเป็น ticket 01–05 ใน [issues/](issues/) เริ่มทำหลังงานตรวจของ ui-redesign #18–20 จบ

## Problem Statement

Whichcraft ค้นหาการติดตั้งได้เฉพาะเครื่องมือที่ผสานกับ Windows หกตัว คือ Java, Node, Python, Go, Flutter และ Git ส่วน Android SDK และ MSVC แสดงข้อมูลอย่างเดียว เครื่องมืออื่นไม่ปรากฏเลย แม้จะอยู่ใน PATH และใช้งานทุกวัน

ตัวอย่างจากเครื่องของผู้ใช้เมื่อ 22 ธันวาคม 2026: Rust, .NET SDK, Deno, pnpm, Docker CLI, kubectl และ GitHub CLI รันได้จาก PATH แต่หน้า Developer tools ไม่พูดถึงสักตัว ผู้ใช้จะรู้ได้ก็ต่อเมื่อพิมพ์ชื่อคำสั่งทีละตัวใน Check command ซึ่งบอกพาธ แต่ไม่บอกเวอร์ชันหรือผู้ดูแล

## Solution

เพิ่มส่วน "Also on this computer" ในหน้า Developer tools แสดงเครื่องมืออื่นที่พบใน PATH แบบแสดงข้อมูลอย่างเดียว (Inventory Only) แต่ละแถวตอบสี่คำถาม:

1. มีเครื่องมืออะไร และเวอร์ชันไหน
2. พิมพ์คำสั่งแล้วไฟล์ไหนรัน
3. มีสำเนาอื่นถูกบังอยู่หรือไม่
4. ใครดูแล เช่น rustup, winget หรือ Docker Desktop

แอปรู้จักเครื่องมือจากรายการที่กำหนดไว้ในโค้ด ไม่เดาจากไฟล์ทุกตัวใน PATH การเพิ่มเครื่องมือธรรมดาหนึ่งตัวคือการเพิ่มข้อมูลหนึ่งรายการ ไม่ใช่การเขียนกฎสลับและถอนใหม่

## ตัวอย่างผลที่คาดบนเครื่องนี้

| เครื่องมือ | เวอร์ชัน | ไฟล์ที่รัน | ผู้ดูแล |
| --- | --- | --- | --- |
| Rust | 1.100.1 (`stable`, default) และอีก 1 toolchain: 1.99.1 | `~\.cargo\bin\rustc.exe` | rustup |
| .NET SDK | 10.0.405 | `C:\Program Files\dotnet\dotnet.exe` | ตัวติดตั้งของ .NET |
| Deno | 2.9.9 | `…\WinGet\Links\deno.exe` ชี้ไป `…\WinGet\Packages\DenoLand.Deno_…\deno.exe` | winget |
| kubectl | อ่านจากคำสั่ง | `C:\Program Files\Docker\Docker\resources\bin\kubectl.exe` | Docker Desktop |

Perl ของ Git for Windows ไม่ควรขึ้นบนเครื่องนี้ เพราะ `C:\Program Files\Git\usr\bin` อยู่ใน PATH เฉพาะภายใน Git Bash ไม่ใช่ PATH ใน registry

## User Stories

1. As a Windows developer, I want to see Rust and my other tools beside the six Integrated Tools, so that Developer tools reflects what is really on this computer.
2. As a Windows developer, I want each tool's version and the exact file that runs, so that I do not have to check commands one by one.
3. As a Windows developer, I want copies hidden by an earlier PATH entry listed, so that I can explain why an update seems to have no effect.
4. As a Windows developer, I want to know what manages a tool, so that I update it with the right program.
5. As a Rust developer, I want every rustup toolchain and the default one shown, so that the single `cargo.exe` on PATH does not hide them.
6. As a Windows developer, I want an unreadable version reported as unreadable, so that I never act on a guess.
7. As a Windows developer, I want scanning to change nothing on my computer and download nothing, so that opening the app is safe.

## Implementation Decisions

### ขอบเขตความสามารถ

- เครื่องมือในส่วนนี้เป็น Inventory Only: ไม่มี Use, Install, Update, Uninstall และไม่เข้า Tool Profile รายชื่อ Integrated Tool และ `ToolKind` ไม่เปลี่ยน
- แต่ละแถวเปิดโฟลเดอร์และคัดลอกพาธได้เท่านั้น
- แสดงเฉพาะตัวที่พบ ไม่แสดงรายการ "ไม่พบ" ของทุกตัวที่รู้จัก

### รายการเครื่องมือที่รู้จัก

รายการอยู่ใน domain แต่ละรายการมีชื่อที่แสดง ชื่อคำสั่ง argument สำหรับถามเวอร์ชัน และวิธีแยกเวอร์ชันจากข้อความ รุ่นแรกมี:

- **ภาษาและ runtime:** Rust, .NET SDK, Bun, Deno, Zig, PHP, Ruby, Perl
- **ตัวจัดการแพ็กเกจ:** pnpm, Yarn, uv
- **Build:** Maven, Gradle, CMake, Ninja, GCC, Clang
- **อื่น ๆ:** Docker CLI, kubectl, GitHub CLI

ไม่รวม npm, pip และ Dart ที่มากับเครื่องมือหกตัวเดิม

### การค้นหา

- ใช้กฎเดียวกับ Check command (`check_command_with`): PATH ของ System ก่อน User และใช้ PATHEXT แถวหนึ่งกับ Check command ต้องไม่ตอบต่างกัน
- ผลนี้คือสิ่งที่ process ใหม่จะได้รับ ไม่ใช่ผลใน shell ที่โหลด profile แล้ว
- ผลแรกคือตัวที่รัน ผลถัดไปคือสำเนาที่ถูกบัง ถ้าสองพาธชี้ไปไฟล์จริงเดียวกันให้นับเป็นสำเนาเดียว
- ถ้าไฟล์เป็น symbolic link ให้แสดงปลายทางด้วย
- เครื่องมือที่ติดตั้งแล้วแต่ไม่อยู่ใน PATH จะไม่พบ UI ต้องบอกว่าส่วนนี้ค้นจาก PATH

### การอ่านเวอร์ชัน

ข้อมูลเวอร์ชันในไฟล์ `.exe` ใช้แทนการรันคำสั่งไม่ได้: บนเครื่องนี้ `rustup.exe`, `kubectl.exe`, `pnpm.exe` และ `perl.exe` ไม่มีข้อมูลนี้ ส่วน `dotnet.exe` บอกเวอร์ชันของ host (10.0.16) ไม่ใช่ SDK (10.0.405) จึงรันคำสั่งถามเวอร์ชันโดยมีกฎดังนี้:

- รันเฉพาะไฟล์ `.exe` ที่พบ ด้วย argument ที่กำหนดในรายการเท่านั้น
- ไม่รัน `.cmd`, `.bat` หรือไฟล์ใน `WindowsApps` แสดงว่าพบ แต่ไม่ได้อ่านเวอร์ชัน พร้อมเหตุผล Maven, Gradle และ pnpm ที่ติดตั้งผ่าน npm มักอยู่ในกลุ่มนี้
- เครื่องมือที่อาจดาวน์โหลดหรือติดต่อเครื่องอื่นตอนถูกถาม ต้องปิดพฤติกรรมนั้นด้วย:
  - pnpm ดาวน์โหลดและรันเวอร์ชันที่ `packageManager` ของโปรเจกต์ระบุเป็นค่าเริ่มต้น ให้ตั้ง `pnpm_config_pm_on_fail=ignore` [5] และ `npm_config_manage_package_manager_versions=false` สำหรับ pnpm 10 [15]
  - pnpm และ Yarn จาก Corepack ก็ดาวน์โหลดเองได้ [6] ตัวเรียกบน Windows เป็น `.cmd` จึงไม่ถูกรันตามกฎข้างบน
  - kubectl ถาม server ด้วยถ้าไม่ระบุ `--client` [7] ให้ใช้ `kubectl version --client`
  - ไฟล์ `.exe` ใน PATH อาจเป็น shim ของ mise ซึ่งติดตั้งเครื่องมือที่ขาดเองเป็นค่าเริ่มต้น [12] ให้ตั้ง `MISE_AUTO_INSTALL=false` กับทุกคำสั่ง ส่วน aqua ก็ติดตั้งเองเช่นกัน [16] ให้ตั้ง `AQUA_DISABLE_LAZY_INSTALL=true`
  - ตัวเรียกของ Volta ดาวน์โหลดเวอร์ชันที่ตั้งไว้เองและไม่พบค่าให้ปิด [13] ถ้ามี `volta-shim.exe` อยู่ในโฟลเดอร์เดียวกันจึงไม่รัน และบอกเหตุผล
  - GitHub CLI ส่ง telemetry และตรวจรุ่นใหม่ได้ [14] ให้ตั้ง `GH_TELEMETRY=false` และ `GH_NO_UPDATE_NOTIFIER=1`
- รันแบบไม่มีหน้าต่าง ด้วย environment ที่คำนวณใหม่จาก registry และใช้โฟลเดอร์ว่างของแอปเป็น working directory เพื่อไม่ให้ไฟล์ของโปรเจกต์มีผล
- จำกัด 5 วินาทีต่อคำสั่ง และรันพร้อมกันไม่เกิน 4 ตัว เมื่อหมดเวลาให้หยุด process นั้นและแสดงว่าอ่านไม่ได้ `ProcessRunner::output` ปัจจุบันยังไม่มีการจำกัดเวลา
- ถ้าข้อความไม่ตรงรูปแบบ ให้แสดงว่าอ่านไม่ได้ ไม่เดาตัวเลข

### กรณีพิเศษ: Rust และ .NET

- **Rust ผ่าน rustup:** `cargo.exe` และ `rustc.exe` ใน `.cargo\bin` เป็น proxy ที่ rustup ใช้เลือก toolchain และติดตั้ง toolchain ที่ขาดเองเป็นค่าเริ่มต้น [1][2] จึงไม่รันผ่าน proxy
  - อ่านรายการด้วย `rustup toolchain list -v` ซึ่งบอกชื่อ พาธ และป้าย `active` กับ `default` ไม่อ่าน `settings.toml` เอง เพราะเอกสารไม่ได้ระบุรูปแบบไฟล์ให้โปรแกรมอื่นใช้
  - ต้องตั้ง `RUSTUP_AUTO_INSTALL=0` เพราะคำสั่งนี้ก็หา active toolchain และอาจติดตั้งได้เช่นกัน ตัวแปรนี้มีตั้งแต่ rustup 1.28.1 ถ้าเก่ากว่านั้นหรือไม่ทราบเวอร์ชัน ให้แสดงเฉพาะชื่อโฟลเดอร์ใน `RUSTUP_HOME\toolchains` และบอกว่าไม่ทราบ default โฟลเดอร์เหล่านี้ถามเวอร์ชันจาก `rustc.exe` ข้างในได้เหมือนกัน
  - รู้เวอร์ชันของ rustup ด้วย `rustup --version` โดยตั้ง `RUSTUP_TOOLCHAIN` เป็นชื่อที่ไม่ใช่ toolchain ทางการ คำสั่งนี้หา active toolchain ด้วยและรุ่นเก่าติดตั้งตัวที่ขาดเองได้ แต่ตัวแปรนี้มาก่อนตัวเลือกอื่น และชื่อที่ไม่ใช่ของทางการจบที่ "ไม่ได้ติดตั้ง" [17]
  - ถามเวอร์ชันจาก `<พาธของ toolchain>\bin\rustc.exe` โดยตรง
  - ถ้าตัว `active` ไม่ใช่ `default` ให้แสดงว่า `RUSTUP_TOOLCHAIN` ชนะ default ถ้าไม่มีตัวไหน `active` ให้บอกว่า toolchain ที่ระบุไว้ไม่ได้ติดตั้ง
  - `active` นับเฉพาะเมื่อผู้ใช้ตั้ง `RUSTUP_TOOLCHAIN` ไว้ เพราะถ้าไม่ได้ตั้ง rustup อาจให้ `active` จาก override หรือ `rust-toolchain.toml` ในโฟลเดอร์ที่อยู่เหนือโฟลเดอร์ว่างของแอป ซึ่งไม่ใช่ค่าทั่วไป
  - บอกว่าโปรเจกต์อาจใช้ toolchain อื่นผ่าน `+toolchain`, `rustup override` หรือ `rust-toolchain.toml` ซึ่งทั้งหมดมาก่อน default [1]
- **.NET:** ใช้ `dotnet --list-sdks` ซึ่งแสดง SDK ทุกตัวพร้อมพาธ [3] นอก Visual Studio และเมื่อไม่มี `global.json` ตัวที่ใช้คือ SDK เวอร์ชันสูงสุดรวม prerelease [4] ถ้าไม่มี SDK ให้บอกว่ามีแต่ runtime และบอกว่า `global.json` ของโปรเจกต์อาจเลือก SDK อื่น

### ผู้ดูแล

ตัดสินจากหลักฐานตามลำดับ และหยุดที่ข้อแรกที่ตรง:

1. **Whichcraft:** ไฟล์อยู่ในที่เก็บการติดตั้งของแอป
2. **rustup:** ไฟล์เป็น proxy ของ rustup ตัดสินเฉพาะแถว Rust เพราะ `cargo install` วางโปรแกรมอื่นไว้ข้าง `rustup.exe` ด้วย
3. **Scoop:** อยู่ใต้ `%USERPROFILE%\scoop` หรือ `%ProgramData%\scoop` หรือค่าใน `SCOOP` กับ `SCOOP_GLOBAL` [8] ไฟล์ใน `shims` มีไฟล์ `.shim` คู่กันที่บอกปลายทาง ให้แสดงปลายทางนั้น
4. **Chocolatey:** อยู่ใต้ `%ChocolateyInstall%` ซึ่งปกติคือ `C:\ProgramData\chocolatey` shim อยู่ใน `bin` [9] ส่วนแพ็กเกจอย่าง MinGW ใส่โฟลเดอร์ใต้ `lib` ลงใน PATH
5. **winget:** รายการถอนการติดตั้งที่ครอบไฟล์จริงมี `WinGetSourceIdentifier` ไม่ตัดสินจากพาธอย่างเดียว เพราะผู้ใช้ย้ายโฟลเดอร์ของ winget ได้ [10] วิธีนี้รู้เฉพาะแพ็กเกจแบบ portable ส่วนโปรแกรมที่ winget เปิดตัวติดตั้งปกติให้จะตกไปข้อ 7
6. **ตัวติดตั้งของ .NET:** `dotnet.exe` อยู่ในโฟลเดอร์ที่ `HKLM\SOFTWARE\dotnet\Setup\InstalledVersions\<arch>\InstallLocation` ระบุ โดยอ่านจาก registry มุมมอง 32-bit เท่านั้น [11]
7. **โปรแกรมอื่น:** รายการถอนการติดตั้งที่โฟลเดอร์ครอบไฟล์นั้น เช่น Git for Windows และ Docker Desktop ถ้าหลายรายการตรง ให้ใช้โฟลเดอร์ที่ลึกที่สุด ถ้าเป็น MSI ที่ไม่บอกโฟลเดอร์ เช่น GitHub CLI ให้ลองวิธีหาโฟลเดอร์ที่ `installer_catalog` ใช้กับ Node และ Go อยู่แล้ว

รายการถอนการติดตั้งที่ระบุทั้งไดรฟ์หรือโฟลเดอร์ร่วม เช่น `C:\Program Files` ไม่นับ เพราะไม่ได้บอกอะไรเกี่ยวกับไฟล์ข้างใน

ผู้ดูแลโหลดแยกจากรายชื่อและเวอร์ชัน เพราะการอ่านรายการถอนการติดตั้งใช้เวลาราว 2 วินาที

ถ้าไม่ตรงข้อใด ให้แสดงว่าไม่ทราบ port `InstallerCatalog` ต้องอ่าน `WinGetSourceIdentifier` เพิ่ม และต้องมีทางอ่าน registry มุมมอง 32-bit สำหรับ .NET

### UI

- ส่วนใหม่อยู่ใต้การ์ดหกใบในหน้า Developer tools และเหนือส่วน SDK เดิม เป็นรายการกระชับ ไม่ใช่การ์ด เพื่อไม่ให้ดูเหมือนสลับได้
- ช่องค้นหาเดิมค้นส่วนนี้ด้วย ค้น `cargo` ต้องเจอ Rust
- โหลดแยกจากการ์ดหกใบและไม่ทำให้การ์ดแสดงช้าลง ถ้าเครื่องมือหนึ่งอ่านไม่ได้ แถวอื่นยังแสดงตามปกติ
- Rescan และการเปลี่ยน PATH ผ่านแอปทำให้ส่วนนี้อ่านใหม่
- ข้อความใหม่ต้องมีครบทั้งหกภาษา

### สถาปัตยกรรม

ตาม ADR-0005: รายการเครื่องมือ การแยกเวอร์ชัน และการตัดสินผู้ดูแลอยู่ใน domain การค้นหาอยู่ใน use case ที่ใช้ port เดิม `Machine`, `ProcessRunner`, `InstallerCatalog` และ `EnvBackend` ฝั่ง React ใช้ MVI ของหน้า Developer tools ไม่เพิ่ม crate หรือ package ใหม่

### คำศัพท์ที่เสนอเพิ่มใน CONTEXT.md

**เครื่องมือที่รู้จัก — Known Tool**: เครื่องมือพัฒนาในรายการของ Whichcraft ที่ค้นหาจาก PATH ได้ แต่ไม่ใช่เครื่องมือที่ผสานกับ Windows จึงแสดงข้อมูลอย่างเดียว

## Testing Decisions

ทดสอบ use case ด้วย fake ของ port ที่มีอยู่ ไม่พึ่งโปรแกรมที่ติดตั้งในเครื่อง:

- ลำดับ System ก่อน User, สำเนาที่ถูกบัง และสองพาธที่เป็นไฟล์เดียวกัน
- การแยกเวอร์ชันของทุกรายการ จากข้อความจริงที่บันทึกไว้
- `.cmd`, `.bat` และไฟล์ใน `WindowsApps` ไม่ถูกรัน
- คำสั่งที่ค้าง ล้มเหลว หรือตอบผิดรูปแบบ ไม่ทำให้แถวอื่นหาย
- rustup: หลาย toolchain, `RUSTUP_HOME`, `active` ต่างจาก `default`, ไม่มี `active`, rustup รุ่นเก่า, ทุกครั้งที่รันมี `RUSTUP_AUTO_INSTALL=0` และไม่มีการรัน proxy
- pnpm และ kubectl ถูกรันด้วยค่าที่ปิดการดาวน์โหลดและการติดต่อ server
- .NET: หลาย SDK และมีแต่ runtime
- ผู้ดูแลแต่ละแบบ รวมถึงโฟลเดอร์ winget ที่ถูกย้าย และไม่ทราบ
- UI: แถวไม่มีปุ่มสลับ ติดตั้ง หรือถอน และค้นด้วยชื่อคำสั่งได้

ตรวจในแอปที่ build แล้วบนเครื่องนี้ เทียบกับตารางตัวอย่างข้างบนและ Check command แล้วยืนยันว่า registry และโฟลเดอร์ `.rustup` ไม่เปลี่ยน

## Out of Scope

- สลับ ติดตั้ง อัปเดต หรือถอนเครื่องมือกลุ่มนี้ รวมถึงการสั่ง `rustup default`
- ค้นหาเครื่องมือที่ไม่อยู่ใน PATH หรือสแกนทั้งดิสก์
- ให้ผู้ใช้เพิ่มเครื่องมือเข้ารายการเอง
- แสดงทุก `.exe` ใน PATH
- เวอร์ชันต่อโปรเจกต์ (ADR-0001)
- ตรวจว่ามีเวอร์ชันใหม่หรือไม่

ถ้าภายหลังให้สลับ Rust ผ่านแอป ควรสั่งผ่าน rustup และทำเป็น spec แยก เพราะไม่ใช่การแก้ PATH จึงใช้ diff และ Undo เดิมไม่ได้

## ข้อตัดสินใจของผู้ใช้ (22 ธันวาคม 2026)

1. **ตำแหน่ง:** อยู่ในหน้า Developer tools เดิม ไม่แยกเป็นหน้าใหม่
2. **การรันคำสั่งถามเวอร์ชัน:** แอปรันเองเมื่อเปิดหน้า ภายใต้กฎใน "การอ่านเวอร์ชัน"
3. **รายการรุ่นแรก:** 20 ตัวตาม "รายการเครื่องมือที่รู้จัก"

## Tickets

1. [ค้นหาเครื่องมือที่รู้จักจาก PATH และแสดงในหน้า Developer tools](issues/01-find-known-tools-on-path.md)
2. [อ่านเวอร์ชันอย่างปลอดภัย](issues/02-read-versions-safely.md)
3. [แสดง .NET SDK และ toolchain ของ Rust](issues/03-dotnet-sdks-and-rust-toolchains.md)
4. [บอกผู้ดูแลของแต่ละเครื่องมือ](issues/04-say-what-manages-each-tool.md)
5. [ตรวจในแอปที่ build แล้ว](issues/05-packaged-acceptance.md)

## หลักฐานและแหล่งอ้างอิง

อ่านเมื่อ 22 ธันวาคม 2026 จากเอกสารของผู้ดูแลแต่ละตัว:

1. rustup, ลำดับการเลือก toolchain: https://rust-lang.github.io/rustup/overrides.html
2. rustup, `RUSTUP_AUTO_INSTALL`, `RUSTUP_HOME`, `RUSTUP_TOOLCHAIN`: https://rust-lang.github.io/rustup/environment-variables.html
3. .NET, ตรวจเวอร์ชันที่ติดตั้ง: https://learn.microsoft.com/dotnet/core/install/how-to-detect-installed-versions
4. .NET, กฎเลือก SDK: https://learn.microsoft.com/dotnet/core/tools/global-json
5. pnpm, `pmOnFail`: https://github.com/pnpm/pnpm.io/blob/main/docs/settings/cli.md
6. Corepack: https://github.com/nodejs/corepack#readme
7. kubectl version: https://kubernetes.io/docs/reference/kubectl/generated/kubectl_version/
8. Scoop, โครงโฟลเดอร์ (หน้านี้ระบุเองว่ายังเป็นฉบับร่าง): https://github.com/ScoopInstaller/Scoop/wiki/Scoop-Folder-Layout ส่วนไฟล์ `.shim` ดูจากโค้ด `lib/core.ps1`
9. Chocolatey, shim: https://github.com/chocolatey/docs/blob/master/src/content/docs/en-us/features/shim.mdx
10. winget, โฟลเดอร์ของแพ็กเกจแบบ portable: https://github.com/microsoft/winget-cli/blob/master/doc/Settings.md
11. .NET, ตำแหน่งติดตั้งใน registry: https://github.com/dotnet/designs/blob/main/accepted/2020/install-locations.md
12. mise, `auto_install` และ `windows_shim_mode`: https://github.com/jdx/mise/blob/main/settings.toml
13. Volta, `ensure_fetched` ใน `Platform::checkout`: https://github.com/volta-cli/volta/blob/main/crates/volta-core/src/platform/mod.rs
14. GitHub CLI, environment variables: https://github.com/cli/cli/blob/trunk/pkg/cmd/root/help_topic.go
15. pnpm 10, `managePackageManagerVersions`: https://github.com/pnpm/pnpm.io/blob/main/versioned_docs/version-10.x/settings.md
16. aqua, Lazy Install: https://aquaproj.github.io/docs/reference/lazy-install
17. rustup, `find_or_install_override_toolchain_or_default` ใน `src/config.rs` ของรุ่น 1.23.1, 1.26.0 และ 1.27.1: https://github.com/rust-lang/rustup/blob/1.27.1/src/config.rs

ตรวจบนเครื่องนี้:

- rustup 1.29.4: `rustup toolchain list -v` เมื่อตั้ง `RUSTUP_AUTO_INSTALL=0` และระบุ toolchain ที่ไม่มีใน `RUSTUP_TOOLCHAIN` ไม่ดาวน์โหลดอะไร และไม่มีบรรทัดไหนเป็น `active` โค้ดของ rustup เรียกขั้นตอนหา active toolchain ในคำสั่งนี้จริง (`list_toolchains` ใน `src/cli/common.rs`)
- `WinGetSourceIdentifier` พบในรายการถอนการติดตั้งของ Deno และ pnpm แต่ไม่พบคำอธิบายในเอกสาร winget ที่อ่าน จึงเป็นข้อสังเกตจากเครื่องจริง
- .NET ลงทะเบียน `C:\Program Files\dotnet\` ไว้ในตำแหน่งตามข้อ 11
- Scoop และ Chocolatey ไม่ได้ติดตั้งบนเครื่องนี้ กฎสองข้อนี้จึงยังไม่ได้ลองกับของจริง
