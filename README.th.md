# Local AI Model Picker

[English](README.md) · **ภาษาไทย**

โปรแกรมบน Windows (เขียนด้วย Rust + [Slint](https://slint.dev) สไตล์ Fluent) ที่ตรวจสเปคเครื่อง ทั้ง CPU, RAM และ VRAM ของการ์ดจอ
แล้วแนะนำ local LLM ที่เหมาะกับเครื่องของคุณ ถ้าตรวจพบค่าผิด (เช่น โน้ตบุ๊กที่มีการ์ดจอสลับได้)
กรอก VRAM หรือ RAM เองได้เลย รายการจะอัปเดตทันที

## คุณสมบัติ

- **ตรวจ hardware อัตโนมัติ**: CPU และ RAM ด้วย `sysinfo`, การ์ดจอและ VRAM ด้วย DXGI (ค่าถูกต้องแม้เกิน 4 GB)
- **กรอกค่าเอง**: แก้ VRAM ของการ์ดจอและ RAM ของระบบได้ และเลือกการ์ดจอใบอื่นจากรายการได้
- **แนะนำ model** จาก catalog ในตัว (Qwen3, Llama, Gemma, Phi-4, DeepSeek-R1, Qwen2.5-Coder, gpt-oss ฯลฯ)
  แบ่งตามที่รัน คือ **GPU** (เร็ว), **GPU+RAM** (ช้ากว่า) หรือ **CPU** (ช้า) พร้อมเลือก quantization ที่ดีที่สุดที่ยังพอดีเครื่อง
- **Rating** (1-5 ดาว): คะแนนความเหมาะสมคร่าวๆ สำหรับเครื่อง*นี้* (ขนาดโมเดลเทียบกับความเร็ว) เป็นการประเมิน ไม่ใช่ผล benchmark
- **กรองตามงาน**: ทั่วไป, เขียนโค้ด, การให้เหตุผล, รูปภาพ
- **ปุ่มคัดลอก**: คัดลอก tag ของ Ollama (เช่น `llama3.2:1b`) ไปยังคลิปบอร์ด
- **UI 14 ภาษา**: อาหรับ (ขวาไปซ้าย), พม่า, จีน, เยอรมัน, อังกฤษ, ฝรั่งเศส, ฮินดี, ญี่ปุ่น, เขมร, เกาหลี, ลาว, โปรตุเกส, สเปน, ไทย
  โปรแกรมจำภาษาที่เลือกไว้ และค่าเริ่มต้นจะตามภาษา UI ของ Windows
- **ไฟล์ exe ไฟล์เดียว ไม่ต้องลงอะไรเพิ่ม**: link C runtime แบบ static จึงไม่ต้องติดตั้ง Visual C++ Redistributable

## การติดตั้ง

ดาวน์โหลด `ModelPicker-Setup-<version>.exe` จากหน้า release แล้วเปิดใช้งาน โดยปกติจะติดตั้งให้ผู้ใช้ปัจจุบัน
(ไม่ต้องใช้สิทธิ์ผู้ดูแลระบบ) ตัวติดตั้งยังไม่ได้เซ็นดิจิทัล Windows SmartScreen จึงอาจแสดงคำเตือน

หรือจะเปิด `model-picker.exe` แบบพกพาโดยตรงก็ได้

## วิธีใช้

1. เปิดโปรแกรม ระบบจะตรวจ CPU, RAM และการ์ดจอให้อัตโนมัติ
2. ถ้า VRAM หรือ RAM ไม่ถูกต้อง ให้แก้ตัวเลข (ถ้าไม่มีการ์ดจอใส่ `0`)
3. กรองตามงานได้ตามต้องการ เลือก model แล้วกด **คัดลอก**
4. ในเทอร์มินัลพิมพ์ `ollama run <tag ที่คัดลอก>`

ขนาดที่แสดงเป็นค่าประมาณ (น้ำหนักโมเดลบวก context ราว 4-8K) การใช้จริงขึ้นกับ runtime คำสั่ง `ollama run <tag>`
จะดึงรุ่น ~Q4 เป็นค่าเริ่มต้น ถ้าตารางแสดง Q5 หรือ Q8 ให้เลือก tag ที่ quant สูงกว่าจาก ollama.com

## การ build

ต้องมี Rust (MSVC toolchain) และ Visual Studio Build Tools พร้อม workload **Desktop development with C++**

```powershell
cargo run --release
cargo test
```

สร้างตัวติดตั้ง (ต้องมี [Inno Setup 6](https://jrsoftware.org/isinfo.php): `winget install JRSoftware.InnoSetup`):

```powershell
powershell -File installer\build-installer.ps1
```

จะได้ `dist\ModelPicker-Setup-<version>.exe` โดยเลขเวอร์ชันอ่านจาก `Cargo.toml`

## การแปลภาษา

ข้อความอยู่ใน `lang/<code>.txt` (รูปแบบ `key=value` บรรทัดละ 1 ค่า) ภาษาอังกฤษใช้เติม key ที่ภาษาอื่นไม่มี
เมื่อเพิ่ม key ใหม่ต้องเพิ่มให้ครบทั้ง 14 ไฟล์ในการแก้ครั้งเดียว `cargo test` จะตรวจว่าชุด key และ placeholder ตรงกันทุกไฟล์

คำแปลเขียนโดย AI และ **ยังไม่ได้ให้เจ้าของภาษาตรวจ** ที่ไม่มั่นใจที่สุดคือ พม่า เขมร ลาว และฮินดี ยินดีรับคำแก้ไข

สำหรับทดสอบ ตั้ง `MODEL_PICKER_LANG=<code>` เพื่อบังคับภาษาโดยไม่บันทึกค่า

## โครงสร้างโปรเจกต์

- `src/hardware.rs`: ตรวจ CPU/RAM และการ์ดจอ/VRAM
- `src/catalog.rs`: catalog ของ model ขนาดคำนวณจากจำนวน parameter
- `src/recommend.rs`: ตรรกะการจัดกลุ่ม (GPU / GPU+RAM / CPU) และคะแนน
- `src/i18n.rs`, `lang/*.txt`: คำแปล การตรวจภาษา และการจำภาษาที่เลือก
- `ui/app.slint`: หน้าจอ UI
- `installer/`: สคริปต์ Inno Setup และสคริปต์ build
- `tools/make-icon.ps1`: สร้าง `assets/icon.ico` และ `assets/icon.png` ใหม่

ดูการเปลี่ยนแปลงของแต่ละเวอร์ชันที่ [RELEASE_NOTES.md](RELEASE_NOTES.md)
