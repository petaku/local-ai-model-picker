# Release notes

[English](#english) · [ภาษาไทย](#ภาษาไทย)

## English

### v0.4.0

- **Update model list** button: downloads the model list from `data/catalog.json` in this repository, validates it, keeps it in
  `%APPDATA%\LocalAiModelPicker`, and shows the model count, the date of the data and when it was last fetched. A failed or invalid
  download keeps the current list and shows the error.
- The model list moved out of the code into `data/catalog.json` (still embedded in the exe as the default). You can also drop your own
  file with the same format into `%APPDATA%\LocalAiModelPicker\catalog.json`.
- **Search Hugging Face**: search GGUF models on huggingface.co and see, per repo, the best ~Q4+ quantization that fits this machine with its
  real file size and an `ollama run hf.co/<repo>:<quant>` command; **Built-in list** goes back. Gated/private repos are skipped. The Ollama command form is untested.
- **Search Ollama library**: same idea for the official models on ollama.com/library, with the download size of each tag. Ollama has no search API, so this
  reads its web pages and may stop working if the site changes its markup.
- 19 new UI texts (7 for the model list, 7 for Hugging Face, 5 for the Ollama library, minus 1 replaced), translated into all 14 languages (not reviewed by native speakers).
- Note: the button needs `data/catalog.json` to be present on the `main` branch of the repository; until it is pushed the download fails with HTTP 404.
- The shipped model list was written from memory and has not been verified against ollama.com.

### v0.3.0

A Windows desktop app that detects your hardware and recommends local AI models that fit it.

**New**
- Fluent-style window (Rust + Slint) with automatic detection of CPU, RAM and GPU VRAM (DXGI, correct above 4 GB).
- Edit GPU VRAM and system RAM by hand when detection is wrong; the recommendations update instantly.
- Recommendations grouped by where they run: GPU (fast), GPU+RAM (slower), CPU (slow), with the best quantization that fits.
- **Rating** column: 1-5 stars for how well a model suits this machine (heuristic, not a benchmark).
- **Copy** button on every row: copies the model's Ollama tag (for example `llama3.2:1b`).
- Task filter: general, coding, reasoning, vision.
- **14 UI languages**: Arabic (right-to-left layout), Burmese, Chinese, German, English, French, Hindi, Japanese, Khmer, Korean,
  Lao, Portuguese, Spanish, Thai. Language menu in the window; the choice is remembered and the default follows the Windows UI language.
- App icon (chip on a black sapphire metallic background) and version number shown in the title bar, the header and the exe properties.
- **Installer** (`ModelPicker-Setup-0.3.0.exe`): per-user install without administrator rights, Start Menu shortcut, optional desktop
  icon, uninstaller. Setup wizard languages: English, Arabic, French, German, Japanese, Korean, Portuguese, Spanish.

**Fixed**
- The exe no longer needs the Visual C++ Redistributable (`VCRUNTIME140.dll was not found` on other PCs): the C runtime is linked statically.
- Simplified Chinese showed empty boxes for some characters; Chinese, Japanese and Korean now use dedicated system fonts.

**Known limitations**
- Translations were written by an AI assistant and have not been reviewed by native speakers (least certain: Burmese, Khmer, Lao, Hindi).
- Model sizes are estimates (weights plus about 4-8K context); real memory use depends on the runtime. `ollama run <tag>` pulls a ~Q4
  build by default even when the table shows Q5 or Q8.
- Model notes (for example "tiny", "multilingual") and the product name are not translated.
- The installer and exe are not code-signed; Windows SmartScreen may warn when they are downloaded.
- The setup wizard has no Chinese, Thai, Hindi, Burmese, Khmer or Lao (Inno Setup ships no files for them); the app itself has all 14.
- Uninstalling keeps `%APPDATA%\LocalAiModelPicker\settings.txt` (the saved language).
- Not tested yet: installing for all users (administrator), upgrading over an older version, and a clean PC without Visual C++ runtimes
  after the static-runtime fix.

### v0.2.0

First version with a graphical interface (replaced the command-line tool): hardware detection, manual VRAM/RAM entry and model
recommendations.

---

## ภาษาไทย

### v0.4.0

- ปุ่ม **ปรับปรุงรายการโมเดล**: ดาวน์โหลดรายการโมเดลจาก `data/catalog.json` ใน repo นี้ ตรวจความถูกต้อง เก็บไว้ใน
  `%APPDATA%\LocalAiModelPicker` และแสดงจำนวนโมเดล วันที่ของข้อมูล และเวลาที่ดึงล่าสุด ถ้าดาวน์โหลดไม่สำเร็จหรือไฟล์ไม่ถูกต้อง
  จะคงรายการเดิมและแสดงข้อผิดพลาด
- ย้ายรายการโมเดลออกจากโค้ดไปอยู่ใน `data/catalog.json` (ยังฝังใน exe เป็นค่าเริ่มต้น) และวางไฟล์รูปแบบเดียวกันของตัวเองที่
  `%APPDATA%\LocalAiModelPicker\catalog.json` ได้
- **ค้นหาใน Hugging Face**: ค้นหาโมเดล GGUF บน huggingface.co และดูต่อ repo ว่า quantization ระดับ ~Q4 ขึ้นไปที่ดีที่สุดที่เครื่องนี้รันได้คืออะไร
  พร้อมขนาดไฟล์จริงและคำสั่ง `ollama run hf.co/<repo>:<quant>` ปุ่ม **รายการในแอป** ใช้กลับ ข้าม repo แบบ gated/private รูปแบบคำสั่ง Ollama ยังไม่ได้ทดสอบ
- **ค้นหาใน Ollama library**: แนวเดียวกันสำหรับโมเดลทางการบน ollama.com/library พร้อมขนาดดาวน์โหลดของแต่ละ tag Ollama ไม่มี API ค้นหา
  จึงอ่านจากหน้าเว็บ และอาจใช้ไม่ได้ถ้าเว็บเปลี่ยนโครงสร้างหน้า
- เพิ่มข้อความ UI ใหม่สุทธิ 19 รายการ (7 สำหรับรายการโมเดล, 7 สำหรับ Hugging Face, 5 สำหรับ Ollama library, ลบ 1 ที่แทนที่แล้ว) แปลครบ 14 ภาษา (ยังไม่ได้ให้เจ้าของภาษาตรวจ)
- หมายเหตุ: ปุ่มนี้ต้องมีไฟล์ `data/catalog.json` บน branch `main` ของ repo ก่อน ถ้ายังไม่ได้ push จะดาวน์โหลดไม่สำเร็จ (HTTP 404)
- รายการโมเดลที่มากับแอปเขียนจากความจำ ยังไม่ได้ตรวจสอบกับ ollama.com

### v0.3.0

โปรแกรมบน Windows ที่ตรวจสเปคเครื่องแล้วแนะนำ local AI model ที่เหมาะกับเครื่อง

**ใหม่**
- หน้าต่างสไตล์ Fluent (Rust + Slint) ตรวจ CPU, RAM และ VRAM ของการ์ดจออัตโนมัติ (ใช้ DXGI ค่าถูกต้องแม้เกิน 4 GB)
- กรอก VRAM ของการ์ดจอและ RAM ของระบบเองได้ เมื่อตรวจพบไม่ถูกต้อง รายการแนะนำอัปเดตทันที
- แนะนำ model แบ่งตามที่รัน: GPU (เร็ว), GPU+RAM (ช้ากว่า), CPU (ช้า) พร้อม quantization ที่ดีที่สุดที่ยังพอดีเครื่อง
- คอลัมน์ **Rating**: 1-5 ดาว บอกความเหมาะสมของ model กับเครื่องนี้ (เป็นการประเมิน ไม่ใช่ benchmark)
- ปุ่ม **คัดลอก** ทุกแถว: คัดลอก tag ของ Ollama (เช่น `llama3.2:1b`)
- กรองตามงาน: ทั่วไป, เขียนโค้ด, การให้เหตุผล, รูปภาพ
- **UI 14 ภาษา**: อาหรับ (เลย์เอาต์ขวาไปซ้าย), พม่า, จีน, เยอรมัน, อังกฤษ, ฝรั่งเศส, ฮินดี, ญี่ปุ่น, เขมร, เกาหลี, ลาว, โปรตุเกส, สเปน, ไทย
  มีเมนูเลือกภาษาในหน้าต่าง จำภาษาที่เลือกไว้ และค่าเริ่มต้นตามภาษา UI ของ Windows
- ไอคอนแอป (รูปชิปบนพื้นสี black sapphire metallic) และเลขเวอร์ชันที่ title bar, หัวหน้าต่าง และ properties ของไฟล์ exe
- **ตัวติดตั้ง** (`ModelPicker-Setup-0.3.0.exe`): ติดตั้งให้ผู้ใช้ปัจจุบันโดยไม่ต้องใช้สิทธิ์ admin, มีทางลัดในเมนู Start,
  ไอคอนบนเดสก์ท็อป (เลือกได้) และตัวถอนการติดตั้ง ภาษาของหน้าจอติดตั้ง: อังกฤษ, อาหรับ, ฝรั่งเศส, เยอรมัน, ญี่ปุ่น, เกาหลี, โปรตุเกส, สเปน

**แก้ไข**
- exe ไม่ต้องใช้ Visual C++ Redistributable อีก (เดิมเครื่องอื่นขึ้น `VCRUNTIME140.dll was not found`) เพราะ link C runtime แบบ static
- ภาษาจีนตัวย่อเคยแสดงเป็นกล่องว่างบางตัวอักษร ตอนนี้จีน ญี่ปุ่น เกาหลีใช้ฟอนต์ของระบบที่กำหนดไว้โดยเฉพาะ

**ข้อจำกัดที่ทราบ**
- คำแปลเขียนโดย AI และยังไม่ได้ให้เจ้าของภาษาตรวจ (ที่ไม่มั่นใจที่สุด: พม่า เขมร ลาว ฮินดี)
- ขนาดของ model เป็นค่าประมาณ (น้ำหนักบวก context ราว 4-8K) การใช้หน่วยความจำจริงขึ้นกับ runtime และคำสั่ง `ollama run <tag>`
  จะดึงรุ่น ~Q4 เป็นค่าเริ่มต้น แม้ตารางจะแสดง Q5 หรือ Q8
- หมายเหตุของ model (เช่น "tiny", "multilingual") และชื่อแอปยังไม่ถูกแปล
- ตัวติดตั้งและ exe ยังไม่ได้เซ็นดิจิทัล Windows SmartScreen อาจแสดงคำเตือนเมื่อดาวน์โหลด
- หน้าจอติดตั้งไม่มีภาษาจีน ไทย ฮินดี พม่า เขมร ลาว (Inno Setup ไม่มีไฟล์ภาษาเหล่านี้) แต่ตัวโปรแกรมมีครบ 14 ภาษา
- การถอนการติดตั้งจะไม่ลบ `%APPDATA%\LocalAiModelPicker\settings.txt` (ภาษาที่บันทึกไว้)
- ยังไม่ได้ทดสอบ: การติดตั้งแบบทุกผู้ใช้ (admin), การอัปเกรดทับรุ่นเก่า และการรันบนเครื่องที่ไม่มี Visual C++ runtime หลังแก้เรื่อง static runtime

### v0.2.0

เวอร์ชันแรกที่มีหน้าจอกราฟิก (แทนที่เครื่องมือ command-line): ตรวจ hardware, กรอก VRAM/RAM เอง และแนะนำ model
