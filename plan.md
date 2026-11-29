# HaumeaDock — แผนการพัฒนา (ฉบับละเอียด)

Dock ลอยด้านล่างจอสำหรับ Windows 10/11 เขียนด้วย Rust ใช้ดีไซน์แบบที่ 2 (Minimal Pill)

> เอกสารนี้เป็นทั้งแผนงานและเอกสารออกแบบ: ทุกเฟสมีงานย่อย เงื่อนไขว่าเสร็จ วิธีทดสอบ และวิธี debug ที่ใช้ได้กับเฟสนั้น
> โค้ดในเอกสารเป็นโครงร่าง (sketch) ไว้บอกแนวทาง ชื่อ API ให้เช็กกับ docs ของ crate เวอร์ชันที่ใช้จริงอีกครั้ง

---

## สารบัญ

1. เป้าหมายและขอบเขต
2. สเปกดีไซน์
3. สถาปัตยกรรม
4. โครงสร้างโปรเจกต์และหน้าที่ของแต่ละไฟล์
5. โมเดลข้อมูลและการไหลของข้อมูล
6. ออกแบบรายโมดูล
7. หลักการเขียนโค้ด
8. การจัดการ error
9. การ debug
10. การทดสอบ
11. แผนงานทีละเฟส
12. ปัญหาที่น่าจะเจอและวิธีแก้
13. ความเสี่ยงและทางเลือกสำรอง

---

## 1. เป้าหมายและขอบเขต

### ต้องมี (v1.0)
- Dock ทรงแคปซูลสีดำ ลอยอยู่กลางจอด้านล่าง เหนือ taskbar ของ Windows และอยู่บนสุดเสมอ
- แสดงแอปที่ปักหมุดไว้ (pinned) + แอปที่เปิดอยู่ (running) ด้วยไอคอนจริงของแต่ละแอป
- คลิกแล้วเปิดแอป/สลับไปหาแอป/ย่อแอป, คลิกขวาแล้วมีเมนู
- นาฬิกาที่ท้าย Dock
- ตั้งค่าผ่านไฟล์ `config.toml`, มี tray icon, เปิดพร้อม Windows ได้
- Dock ไม่แย่งโฟกัส และคลิกตรงพื้นที่โปร่งใสรอบ Dock แล้วทะลุไปหน้าต่างข้างล่าง

### เป้าด้านประสิทธิภาพ
| ตัวชี้วัด | เป้า |
|---|---|
| RAM | ต่ำกว่า 40 MB |
| CPU ตอนว่าง | ประมาณ 0% (repaint เฉพาะตอนมีอะไรเปลี่ยน) |
| เวลาเปิดโปรแกรม | ต่ำกว่า 500 ms |
| เปิด/ปิดแอปแล้ว Dock อัปเดตภายใน | 100 ms |
| GDI handle | คงที่ ไม่ค่อยๆ เพิ่มขึ้น (ถ้าเพิ่มแปลว่ามี leak) |

### ยังไม่ทำใน v1 (เก็บไว้ทีหลัง)
- แทนที่ taskbar ของ Windows ทั้งหมด
- รองรับหลายจอ (v1 แสดงแค่จอหลัก)
- พรีวิวหน้าต่าง (thumbnail) ตอน hover
- ธีมอื่นๆ หรือแอนิเมชันขยายแบบ macOS

---

## 2. สเปกดีไซน์ (Minimal Pill)

| ส่วน | ค่า |
|---|---|
| พื้น Dock | `#17171a` มุมโค้งเต็ม (ครึ่งหนึ่งของความสูง) |
| padding ของ Dock | ตั้ง 6 px / นอน 8 px |
| ระยะห่างระหว่างปุ่ม | 4 px |
| ปุ่ม | วงกลม 46×46 px, ไอคอนแอปข้างใน 28 px |
| ปุ่มตอน hover | พื้น `#232327` |
| ปุ่มของแอปที่ active | พื้น `#2a2a2f` |
| สีเน้น (accent) | `#f5b54a` (แก้ได้ใน config) |
| จุดใต้ไอคอน | วงกลม 4 px ห่างขอบล่างปุ่ม 3 px: สีเน้น = active, `#78716c` = เปิดอยู่, ไม่มีจุด = ปักหมุดไว้แต่ยังไม่เปิด |
| เส้นคั่น | 1×24 px สี `#3f3f46` เว้นซ้ายขวา 8 px (คั่นระหว่างแอปกับนาฬิกา และระหว่างแอปปักหมุดกับแอปที่เปิดอยู่ถ้ามีทั้งสองแบบ) |
| นาฬิกา | `#e7e5e4` 14 px ตัวหนา ตัวเลขกว้างเท่ากัน รูปแบบ `HH:MM` |
| Tooltip | พื้น `#17171a` ขอบ `#3f3f46` ตัวอักษร `#e7e5e4` 12 px อยู่เหนือปุ่ม 8 px |
| ฟอนต์ | Inter (ละติน) + Noto Sans Thai (ไทย) ฝังไว้ในโปรแกรม |
| ระยะจากขอบล่าง work area | 12 px (แก้ได้ใน config) |
| แอนิเมชัน | สีพื้นปุ่ม fade 120 ms, จุดสถานะ fade 150 ms |

ค่าทั้งหมดนี้จะอยู่ใน `theme.rs` ที่เดียว ห้ามใส่ตัวเลขสีหรือขนาดตรงๆ ในโค้ดวาด UI

---

## 3. สถาปัตยกรรม

### 3.1 แบ่งเป็น 3 ชั้น

```
┌──────────────────────────────────────────────┐
│  UI layer (egui)                             │
│  ui/  — วาด Dock, รับคลิก, ส่ง Command        │
└───────────────┬──────────────────────────────┘
                │ อ่าน DockState / ส่ง Command
┌───────────────▼──────────────────────────────┐
│  Core layer (Rust ล้วน ไม่มี Win32)           │
│  core/ — DockState, reconcile, ลำดับ, config  │
└───────────────┬──────────────────────────────┘
                │ ผ่าน trait Platform
┌───────────────▼──────────────────────────────┐
│  Platform layer                              │
│  platform/windows/ — Win32 ทั้งหมด (unsafe)   │
│  platform/fake/    — ข้อมูลปลอมไว้เทสต์        │
└──────────────────────────────────────────────┘
```

**กฎ:**
- `unsafe` และ `windows` crate อยู่ได้แค่ใน `platform/windows/` เท่านั้น
- `core/` ต้อง compile และเทสต์บน Linux ได้ (ใช้ `cargo test` บนเครื่อง Arch ได้เลย)
- UI ไม่เรียก Win32 ตรงๆ แต่ส่ง `Command` ผ่าน trait

### 3.2 trait Platform (หัวใจของการแยกชั้น)

```rust
pub trait Platform {
    /// รายการหน้าต่างระดับบนสุดทั้งหมดพร้อมข้อมูลดิบ (ยังไม่กรอง)
    fn list_windows(&self) -> Vec<RawWindow>;
    fn foreground_window(&self) -> Option<WindowId>;
    fn activate(&self, id: WindowId) -> Result<(), PlatformError>;
    fn minimize(&self, id: WindowId) -> Result<(), PlatformError>;
    fn close(&self, id: WindowId) -> Result<(), PlatformError>;
    fn launch(&self, exe: &Path) -> Result<(), PlatformError>;
    fn work_area(&self) -> Rect;            // หน่วย physical pixel
    fn is_fullscreen_app_active(&self) -> bool;
}
```

`WindowId` เป็น newtype ของ `isize` (HWND แปลงมา) เพราะ `HWND` ไม่ใช่ `Send`

### 3.3 โมเดล thread

| Thread | หน้าที่ | สื่อสารด้วย |
|---|---|---|
| **main (UI)** | eframe/winit event loop, วาด UI, เรียก `Platform` เมื่อผู้ใช้คลิก, สร้าง tray icon | — |
| **win-events** | `SetWinEventHook` + message loop ของตัวเอง | ส่ง `PlatformEvent` ผ่าน channel + `ctx.request_repaint()` |
| **icon-loader** | ดึงไอคอนจาก exe แปลงเป็น RGBA | รับ path ทาง channel, ส่ง `IconReady { path, rgba, w, h }` กลับ |

**ทำไมแยก thread:**
- `SetWinEventHook` แบบ `WINEVENT_OUTOFCONTEXT` ต้องมี message loop บน thread ที่ hook เราไม่ได้คุม message loop ของ winit โดยตรง เลยแยก thread ไปเลยง่ายกว่า
- การดึงไอคอน (โดยเฉพาะครั้งแรก) อาจช้า 10–50 ms ต่อแอป ถ้าทำบน UI thread Dock จะกระตุก

**หลักการอัปเดตแบบ "dirty flag":**
event จาก hook ไม่ต้องอัปเดต state ทีละชิ้น แค่บอกว่า "มีอะไรเปลี่ยน" แล้ว UI จะ enumerate หน้าต่างใหม่ทั้งหมด (debounce 50 ms) วิธีนี้ง่าย ไม่มีบั๊กเรื่อง state ไม่ตรงกัน และ EnumWindows ใช้เวลาไม่ถึง 1–2 ms อยู่แล้ว

```
hook callback ──(Dirty)──► channel ──► UI: ถ้า dirty และผ่านไป 50ms → reconcile()
                                       + polling สำรองทุก 2 วินาที (กันพลาด event)
```

---

## 4. โครงสร้างโปรเจกต์และหน้าที่ของแต่ละไฟล์

```
haumea-dock/
├─ Cargo.toml
├─ build.rs                     # ฝังไอคอน + manifest (DPI aware) ด้วย winres
├─ plan.md
├─ README.md
├─ assets/
│  ├─ fonts/Inter-SemiBold.ttf, NotoSansThai-Regular.ttf
│  ├─ icon.ico                  # ไอคอนโปรแกรม + tray
│  └─ app.manifest              # PerMonitorV2 DPI awareness
├─ src/
│  ├─ main.rs                   # จุดเริ่ม: single instance, logger, config, run_native
│  ├─ app.rs                    # DockApp: ถือ state ทั้งหมด, impl eframe::App
│  ├─ cli.rs                    # flag: --dump-windows, --debug, --config <path>
│  │
│  ├─ core/
│  │  ├─ mod.rs
│  │  ├─ model.rs               # DockItem, AppKey, WindowInfo, WindowId
│  │  ├─ filter.rs              # should_show(&RawWindow) -> FilterResult (pure fn)
│  │  ├─ reconcile.rs           # รวมหน้าต่าง + pinned → Vec<DockItem> (pure fn)
│  │  ├─ command.rs             # enum Command + ตัดสินว่าคลิกแล้วทำอะไร
│  │  ├─ config.rs              # struct Config, load/save, validate
│  │  └─ layout.rs              # คำนวณขนาด/ตำแหน่ง Dock จาก work area + DPI
│  │
│  ├─ ui/
│  │  ├─ mod.rs
│  │  ├─ theme.rs               # สี ขนาด เวลาแอนิเมชันทั้งหมด
│  │  ├─ fonts.rs               # โหลดฟอนต์เข้า egui
│  │  ├─ dock.rs                # วาดแคปซูล + วนวาดปุ่ม
│  │  ├─ button.rs              # วิดเจ็ตปุ่มไอคอน (hover, active, จุด)
│  │  ├─ clock.rs               # นาฬิกา + คำนวณเวลา repaint ครั้งถัดไป
│  │  ├─ context_menu.rs        # เมนูคลิกขวา
│  │  ├─ icons.rs               # IconCache: path → TextureHandle
│  │  └─ debug_panel.rs         # หน้าต่าง debug (เปิดด้วย --debug)
│  │
│  ├─ platform/
│  │  ├─ mod.rs                 # trait Platform, RawWindow, PlatformEvent, PlatformError
│  │  ├─ fake.rs                # FakePlatform ไว้เทสต์และพัฒนา UI บน Linux
│  │  └─ windows/
│  │     ├─ mod.rs              # WinPlatform impl Platform
│  │     ├─ handles.rs          # RAII wrapper: OwnedIcon, OwnedBitmap, OwnedDC, OwnedHandle
│  │     ├─ enumerate.rs        # EnumWindows → Vec<RawWindow>
│  │     ├─ process.rs          # HWND → pid → path .exe, ชื่อแอป
│  │     ├─ uwp.rs              # หาแอปจริงของ ApplicationFrameHost
│  │     ├─ activate.rs         # สลับ/ย่อ/ปิด/เปิดแอป
│  │     ├─ icon_extract.rs     # HICON → RGBA
│  │     ├─ icon_thread.rs      # thread ดึงไอคอน
│  │     ├─ events.rs           # thread SetWinEventHook
│  │     ├─ dock_window.rs      # ตั้ง ex-style, region, z-order ให้หน้าต่าง Dock
│  │     ├─ monitor.rs          # work area, DPI, ตรวจแอปเต็มจอ
│  │     ├─ autostart.rs        # registry Run key
│  │     └─ single_instance.rs  # named mutex
│  │
│  ├─ tray.rs                   # tray icon + เมนู
│  └─ logging.rs                # log ลง console (debug) + ไฟล์ (release)
└─ tests/
   ├─ reconcile_tests.rs
   ├─ filter_tests.rs
   └─ config_tests.rs
```

### Cargo.toml (เป้าหมาย)

```toml
[dependencies]
eframe = { version = "0.37", default-features = false, features = ["glow", "x11", "wayland"] }  # glow: RAM ต่ำกว่า wgpu มาก (วัดในเฟส 1)
log = "0.4"
serde = { version = "1", features = ["derive"] }
toml = "0.8"
dirs = "6"
chrono = "0.4"
thiserror = "2"
anyhow = "1"
crossbeam-channel = "0.5"

[target.'cfg(windows)'.dependencies]
windows = { version = "0.62", features = [
  "Win32_Foundation",
  "Win32_UI_WindowsAndMessaging",
  "Win32_UI_Accessibility",          # SetWinEventHook
  "Win32_UI_Shell",                  # SHGetFileInfoW, ShellExecuteW
  "Win32_UI_HiDpi",                  # GetDpiForMonitor
  "Win32_Graphics_Gdi",
  "Win32_Graphics_Dwm",
  "Win32_System_Threading",          # OpenProcess, QueryFullProcessImageNameW, CreateMutexW
  "Win32_System_Registry",
  "Win32_System_Com",
] }
tray-icon = "0.21"
simplelog = "0.12"

[build-dependencies]
winres = "0.1"

[profile.release]
opt-level = 3
lto = true
codegen-units = 1
strip = true
panic = "abort"
```

> เวอร์ชันของ `toml`, `dirs`, `tray-icon` ฯลฯ ให้เช็กเวอร์ชันล่าสุดด้วย `cargo add` ตอนเริ่มจริง

---

## 5. โมเดลข้อมูลและการไหลของข้อมูล

### 5.1 ชนิดข้อมูลหลัก

```rust
/// ข้อมูลดิบจาก Platform ยังไม่กรอง
pub struct RawWindow {
    pub id: WindowId,
    pub title: String,
    pub class_name: String,
    pub pid: u32,
    pub exe_path: Option<PathBuf>,   // None = เปิด process ไม่ได้ (เช่น แอป admin)
    pub visible: bool,
    pub has_owner: bool,
    pub ex_style: u32,
    pub cloaked: bool,
    pub minimized: bool,
}

/// key ที่ใช้รวมหน้าต่างเป็นแอปเดียว
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum AppKey {
    Exe(PathBuf),          // ปกติ: path ของ .exe (ตัวพิมพ์เล็ก ใช้ \ )
    Aumid(String),         // แอป UWP/Store: AppUserModelID
    Unknown(WindowId),     // หา exe ไม่ได้ → แยกเป็นปุ่มต่อหน้าต่าง
}

pub struct DockItem {
    pub key: AppKey,
    pub name: String,
    pub pinned: bool,
    pub windows: Vec<WindowId>,     // เรียงตาม z-order (หน้าสุดก่อน)
    pub is_active: bool,            // มีหน้าต่างไหนเป็น foreground
}
```

### 5.2 ฟังก์ชัน reconcile (pure function ทดสอบได้ง่าย)

```rust
pub fn reconcile(
    pinned: &[PinnedApp],
    windows: &[RawWindow],          // ผ่าน filter แล้ว
    foreground: Option<WindowId>,
    prev_order: &[AppKey],          // ลำดับเดิม เพื่อไม่ให้ปุ่มกระโดดไปมา
) -> Vec<DockItem>
```

กติกาการเรียง:
1. แอปที่ปักหมุด ตามลำดับใน config เสมอ
2. แอปที่เปิดอยู่แต่ไม่ได้ปักหมุด ตามลำดับเดิม (`prev_order`) แอปใหม่ต่อท้าย
3. แอปที่ปิดหมดทุกหน้าต่างและไม่ได้ปักหมุด → ลบออก

### 5.3 การไหลของข้อมูลในหนึ่งเฟรม

```
update():
  1. ดึง event จาก channel ทั้งหมด (try_recv วนจนหมด)
     - Dirty          → ตั้ง dirty_at = now
     - IconReady(..)  → ctx.load_texture → ใส่ IconCache
     - TrayEvent(..)  → จัดการเมนู tray
  2. ถ้า dirty และ now - dirty_at >= 50ms หรือ poll ครบ 2s
     → windows = platform.list_windows() |> filter
     → items = reconcile(...)
     → ไอคอนไหนยังไม่มีใน cache → ส่ง path ไป icon-loader
     → ถ้าจำนวนปุ่มเปลี่ยน → คำนวณขนาดหน้าต่างใหม่ (layout) → ViewportCommand::InnerSize / OuterPosition
  3. วาด UI → ได้ Vec<Command> จากการคลิก
  4. ทำ Command ทีละตัวผ่าน platform → ตั้ง dirty
  5. ขอ repaint ครั้งถัดไป: ตอนนาฬิกาเปลี่ยนนาที หรือตอนแอนิเมชันยังไม่จบ
```

---

## 6. ออกแบบรายโมดูล

### 6.1 `core/filter.rs` — เลือกว่าหน้าต่างไหนควรขึ้น Dock

ใช้กติกาเดียวกับที่ Alt+Tab / taskbar ใช้ และคืนเหตุผลกลับมาด้วยเพื่อ debug ได้

```rust
pub enum FilterResult {
    Show,
    Hide(&'static str),   // เหตุผล เช่น "invisible", "has owner", "tool window", "cloaked", "no title", "self"
}

pub fn should_show(w: &RawWindow, self_id: WindowId) -> FilterResult {
    if w.id == self_id                       { return Hide("self"); }
    if !w.visible                            { return Hide("invisible"); }
    if w.cloaked                             { return Hide("cloaked"); }
    if w.ex_style & WS_EX_APPWINDOW != 0     { return Show; }       // บังคับโชว์
    if w.has_owner                           { return Hide("has owner"); }
    if w.ex_style & WS_EX_TOOLWINDOW != 0    { return Hide("tool window"); }
    if w.ex_style & WS_EX_NOACTIVATE != 0    { return Hide("noactivate"); }
    if w.title.is_empty()                    { return Hide("no title"); }
    if IGNORED_CLASSES.contains(&w.class_name.as_str()) { return Hide("ignored class"); }
    Show
}
// IGNORED_CLASSES: "Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd", "Windows.UI.Core.CoreWindow"
```

ค่าคงที่ `WS_EX_*` ให้ประกาศเป็น `u32` ใน core เอง (ไม่ import จาก `windows` crate) เพื่อให้ core ไม่ผูกกับ Win32

### 6.2 `platform/windows/enumerate.rs`

- `EnumWindows` + callback ที่ push ลง `Vec<RawWindow>` ผ่าน `LPARAM`
- ข้อมูลที่เก็บ: `GetWindowTextW`, `GetClassNameW`, `GetWindowThreadProcessId`, `IsWindowVisible`, `GetWindow(GW_OWNER)`, `GetWindowLongPtrW(GWL_EXSTYLE)`, `DwmGetWindowAttribute(DWMWA_CLOAKED)`, `IsIconic`
- **ห้าม panic ใน callback** (panic ข้าม FFI = โปรแกรมพังทันที) ใช้ `unwrap_or_default` / ข้ามไปเลยถ้า error
- cache `pid → exe_path` ไว้ (เคลียร์ทุก 30 วินาที) เพราะ `OpenProcess` ทุกเฟรมเปลือง

### 6.3 `platform/windows/process.rs`

```
HWND → GetWindowThreadProcessId → pid
pid  → OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION) → QueryFullProcessImageNameW → path
path → ชื่อแอป: อ่าน FileDescription จาก version info (GetFileVersionInfoW)
       ถ้าไม่มี → ใช้ชื่อไฟล์ไม่มีนามสกุล
```

- แอปที่รันแบบ admin: `OpenProcess` จะได้ `ERROR_ACCESS_DENIED` ถ้า Dock ไม่ได้รันแบบ admin → ใช้ `AppKey::Unknown(hwnd)` และใช้ไอคอนจาก `WM_GETICON` แทน
- ปิด handle ด้วย RAII `OwnedHandle` เสมอ

### 6.4 `platform/windows/uwp.rs` — แอปจาก Store (Calculator, Settings ฯลฯ)

ปัญหา: หน้าต่างของแอปพวกนี้เป็นของ `ApplicationFrameHost.exe` ทุกตัว ถ้าใช้ exe path ตรงๆ แอป Store ทุกตัวจะถูกรวมเป็นปุ่มเดียว

แนวทาง (เรียงจากง่ายไปยาก):
1. อ่าน AppUserModelID ของหน้าต่างด้วย `SHGetPropertyStoreForWindow` + `PKEY_AppUserModel_ID` → ใช้เป็น `AppKey::Aumid`
2. ถ้าไม่ได้ → `EnumChildWindows` หาหน้าต่างลูกที่ pid ไม่ใช่ของ ApplicationFrameHost แล้วใช้ exe ของ pid นั้น
3. ไอคอนของ UWP: เวอร์ชันแรกใช้ `WM_GETICON` ไปก่อน (อาจได้ไอคอนเล็ก) ส่วนการอ่านโลโก้จาก package manifest เก็บไว้ทีหลัง

### 6.5 `platform/windows/icon_extract.rs` — ไอคอน → RGBA

ลำดับการลองหาไอคอน:
1. `SHDefExtractIconW` จาก exe ที่ขนาดพิกเซลจริง (Windows เลือกภาพที่ใกล้สุดใน .ico แล้วย่อให้) ← คมสุด, ไม่ต้องใช้ COM/IImageList (เปลี่ยนจากแผนเดิมในเฟส 3)
2. `SHGetFileInfoW(SHGFI_ICON | SHGFI_LARGEICON)` (32 px)
3. `SendMessageTimeoutW(WM_GETICON, ICON_BIG)` จากหน้าต่าง (ใส่ timeout 50 ms เผื่อแอปค้าง)
4. `GetClassLongPtrW(GCLP_HICON)`
5. ไม่เจอเลย → ใช้ตัวอักษรแรกในวงกลม (วาดใน UI)

แปลง HICON → RGBA:
```
1. สร้าง DIB section 32 bpp ขนาด size×size (top-down: biHeight ติดลบ)
2. สร้าง memory DC + SelectObject(bitmap)
3. DrawIconEx(dc, 0, 0, hicon, size, size, 0, null, DI_NORMAL)
4. อ่าน pixel จาก DIB: เป็น BGRA → สลับเป็น RGBA
5. ถ้า alpha ทุก pixel = 0 (ไอคอนเก่าแบบไม่มี alpha) → วาด DI_MASK แยก แล้วสร้าง alpha จาก mask
6. ข้อมูลที่ได้เป็น premultiplied alpha → ใช้ egui::ColorImage::from_rgba_premultiplied
7. ปล่อยทุกอย่าง: DeleteDC, DeleteObject(bitmap), DestroyIcon (ผ่าน RAII)
```

**ต้องเรียก `CoInitializeEx` บน icon thread** ก่อนใช้ `SHGetFileInfoW`/`IImageList`

### 6.6 `ui/icons.rs` — IconCache

```rust
pub struct IconCache {
    textures: HashMap<AppKey, TextureHandle>,
    pending: HashSet<AppKey>,            // ส่งไปขอแล้ว รอผล กันส่งซ้ำ
    failed: HashSet<AppKey>,             // หาไม่ได้ ไม่ต้องขอใหม่
}
```
- ใช้ texture options แบบ `TextureOptions::LINEAR` ให้ย่อแล้วไม่แตก
- ไม่ลบไอคอนออกจาก cache ตอนแอปปิด (เปิดใหม่จะได้ไม่ต้องโหลดใหม่) แต่จำกัดไว้ 256 รายการ

### 6.7 `platform/windows/activate.rs` — คลิกแล้วทำอะไร

ตัดสินใจใน core (`command.rs`) แล้วค่อยให้ platform ทำ:

| สถานะของแอป | คลิกซ้าย | 
|---|---|
| ไม่ได้เปิด (ปักหมุดอย่างเดียว) | `Launch(exe)` → `ShellExecuteW(open)` |
| เปิด 1 หน้าต่าง ไม่ได้ active | `Activate(hwnd)` |
| เปิด 1 หน้าต่าง active อยู่ | `Minimize(hwnd)` |
| เปิดหลายหน้าต่าง ไม่ได้ active | `Activate(หน้าต่างบนสุด)` |
| เปิดหลายหน้าต่าง active อยู่ | `Activate(หน้าต่างถัดไป)` (วนไปเรื่อยๆ) |
| คลิกกลาง (middle) | `Launch(exe)` เปิดหน้าต่างใหม่ |

`Activate(hwnd)`:
```
if IsIconic(hwnd) { ShowWindow(hwnd, SW_RESTORE) }
SetForegroundWindow(hwnd)
ถ้าคืน false → fallback: ส่ง ALT key จำลองด้วย SendInput แล้วลอง SetForegroundWindow อีกครั้ง
```

> ทำไม SetForegroundWindow ถึงทำงานได้ทั้งที่ Dock ไม่รับโฟกัส: Windows อนุญาตให้ process ที่ได้รับ input ล่าสุด (คลิกเมาส์) สลับหน้าต่างได้ ซึ่งก็คือ Dock ตอนที่ผู้ใช้คลิก

### 6.8 `platform/windows/dock_window.rs` — ทำให้หน้าต่าง Dock ทำตัวถูก

ทำครั้งเดียวตอนเริ่ม (ใน creation closure ของ `run_native`):

1. **เอา HWND ของตัวเอง:** ใช้ `raw-window-handle` จาก `CreationContext` (ถ้า eframe เวอร์ชันนั้นรองรับ) ถ้าไม่ได้ ใช้ `FindWindowW(null, "HaumeaDock")` เป็นทางสำรอง
2. **ตั้ง extended style:**
   - `WS_EX_NOACTIVATE` → คลิกแล้วไม่แย่งโฟกัส
   - `WS_EX_TOOLWINDOW` → ไม่ขึ้นใน Alt+Tab และ taskbar
   - `WS_EX_TOPMOST` → อยู่บนสุด (eframe ตั้งให้แล้วผ่าน `with_always_on_top`)
3. **ให้คลิกทะลุพื้นที่โปร่งใส:** ใช้ `SetWindowRgn(hwnd, CreateRoundRectRgn(...))` เป็นรูปแคปซูล
   - ข้อเสีย: เงาที่วาดนอกแคปซูลจะโดนตัด → v1 ไม่ใส่เงา (พื้นดำบนวอลเปเปอร์ก็ดูชัดอยู่แล้ว)
   - ต้องเรียก `SetWindowRgn` ใหม่ทุกครั้งที่ขนาด Dock เปลี่ยน
   - หน่วยของ region เป็น physical pixel → คูณ DPI scale ก่อน
4. **กันโดนหน้าต่าง topmost ตัวอื่นทับ:** ทุกครั้งที่ foreground เปลี่ยน เรียก `SetWindowPos(HWND_TOPMOST, SWP_NOMOVE|SWP_NOSIZE|SWP_NOACTIVATE)` ซ้ำ

### 6.9 `core/layout.rs` + `platform/windows/monitor.rs` — ขนาดและตำแหน่ง

```
work_area (physical px)   ← SystemParametersInfoW(SPI_GETWORKAREA) หรือ GetMonitorInfoW(rcWork)
scale                     ← GetDpiForMonitor / 96  (หรือ ctx.pixels_per_point())
dock_w (logical)          = padding*2 + n*46 + (n-1)*4 + ส่วนนาฬิกา + เส้นคั่น
dock_h (logical)          = 46 + 6*2 = 58
x (logical)               = (work_area.left + (work_area.width - dock_w*scale)/2) / scale
y (logical)               = (work_area.bottom - (dock_h + margin)*scale) / scale
```

- ต้องฝัง manifest แบบ **PerMonitorV2** ใน `build.rs` ไม่งั้นที่ DPI 150% Windows จะยืดภาพจนเบลอ
- เช็ก work area ใหม่ทุกครั้งที่ poll 2 วินาที เผื่อผู้ใช้ย้าย/ซ่อน taskbar หรือเปลี่ยนความละเอียดจอ
- ย้ายหน้าต่างด้วย `ViewportCommand::OuterPosition` และ `ViewportCommand::InnerSize` เฉพาะตอนค่าเปลี่ยนจริง (เปรียบเทียบกับค่าเดิมก่อน ไม่งั้นจะสั่งทุกเฟรม)

### 6.10 `platform/windows/events.rs` — รู้ทันทีเมื่อหน้าต่างเปลี่ยน

```rust
static EVENT_TX: OnceLock<(Sender<PlatformEvent>, egui::Context)> = OnceLock::new();

pub fn spawn(tx: Sender<PlatformEvent>, ctx: egui::Context) {
    EVENT_TX.set((tx, ctx)).ok();
    std::thread::Builder::new().name("win-events".into()).spawn(|| unsafe {
        let hooks = [
            SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(cb), 0, 0, FLAGS),
            SetWinEventHook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, ...),
            SetWinEventHook(EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE, ...),        // create/destroy/show/hide
            SetWinEventHook(EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE, ...),
            SetWinEventHook(EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED, ...),
        ];
        // message loop: GetMessageW / TranslateMessage / DispatchMessageW
        // ออกเมื่อได้ WM_QUIT → UnhookWinEvent ทุกตัว
    });
}
// FLAGS = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS

unsafe extern "system" fn cb(_h, event, hwnd, id_object, id_child, _thread, _time) {
    if id_object != OBJID_WINDOW || id_child != CHILDID_SELF { return; }  // สนใจแค่ตัวหน้าต่าง
    if let Some((tx, ctx)) = EVENT_TX.get() {
        let _ = tx.try_send(PlatformEvent::Dirty);
        ctx.request_repaint();
    }
}
```

- callback ไม่มี user data → ต้องใช้ `static OnceLock` เก็บ sender
- `EVENT_OBJECT_*` ยิงถี่มาก (ทุก control ในทุกแอป) → กรองด้วย `OBJID_WINDOW` + ใช้ `try_send` บน bounded channel ขนาดเล็ก ถ้าเต็มก็ทิ้ง เพราะ Dirty หนึ่งตัวก็พอแล้ว
- ตอนปิดโปรแกรม: `PostThreadMessageW(thread_id, WM_QUIT)` ให้ thread ออกเอง

### 6.11 `ui/` — การวาดด้วย egui

- วาดแคปซูลเองด้วย `ui.painter().rect_filled(rect, CornerRadius::same(h/2), theme::BG)` แทนการใช้ Frame เพื่อคุมได้ทุกพิกเซล
- ปุ่ม: `ui.allocate_exact_size(vec2(46,46), Sense::click())` แล้ววาดเอง
  - สีพื้น: `ctx.animate_bool_with_time(id, hovered, 0.12)` แล้ว lerp ระหว่างสี
  - ไอคอน: `painter.image(texture.id(), icon_rect, uv, Color32::WHITE)`
  - จุดสถานะ: `painter.circle_filled(...)` ค่อยๆ เปลี่ยนสีด้วย animate
- Tooltip: `response.on_hover_ui_at_pointer` หรือวาดเองเหนือปุ่ม (ต้องเผื่อพื้นที่หน้าต่างด้านบน → ใช้ `egui::Area` + `Order::Tooltip` แต่ tooltip จะโดน window region ตัด → **ทางแก้:** เปิด viewport ย่อยสำหรับ tooltip หรือขยาย region ตอน hover ชั่วคราว; v1 ใช้วิธีขยายความสูงหน้าต่าง + region ตอน hover)
- เมนูคลิกขวา: `response.context_menu(|ui| { ... })` ปัญหาเดียวกับ tooltip เรื่องพื้นที่ → ใช้ viewport ย่อย (`ctx.show_viewport_immediate`) วางเหนือ Dock
- ลากเรียงลำดับ (เฟส 5): `Sense::click_and_drag()` + คำนวณ index ปลายทางจากตำแหน่ง x ของเมาส์

### 6.12 `ui/clock.rs` — นาฬิกาที่ไม่เปลือง CPU

```rust
let now = chrono::Local::now();
let secs_to_next_minute = 60 - now.second() as u64;
ctx.request_repaint_after(Duration::from_secs(secs_to_next_minute));
```
ไม่ต้อง repaint ทุกวินาที

### 6.13 `core/config.rs`

```toml
# %APPDATA%\HaumeaDock\config.toml
version = 1
accent = "#f5b54a"
show_clock = true
clock_format = "%H:%M"
bottom_margin = 12
hide_on_fullscreen = true
start_with_windows = false

[[pinned]]
path = "C:\\Windows\\explorer.exe"
name = "ไฟล์"          # ไม่ใส่ก็ได้ จะอ่านจาก exe

[[pinned]]
path = "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe"
```

- ใช้ `#[serde(default)]` ทุก field → ไฟล์ขาดบาง key ก็ยังโหลดได้
- validate หลังโหลด: สีต้องเป็น `#rrggbb`, margin 0–200, path ที่ไม่มีอยู่จริง → เตือนใน log แต่ยังแสดง (เป็นปุ่มสีเทา)
- ไฟล์พัง (parse ไม่ได้) → **ห้ามเขียนทับ** ให้ rename เป็น `config.toml.broken` แล้วใช้ค่าเริ่มต้น + แจ้งผ่าน tray notification
- เขียนแบบ atomic: เขียนลง `config.toml.tmp` แล้ว `rename` ทับ กันไฟล์พังตอนไฟดับ
- hot reload: เช็ก `modified()` ของไฟล์ทุก 2 วินาที (ตอน poll) ถ้าเปลี่ยนก็โหลดใหม่

### 6.14 `tray.rs`

- `tray-icon` ต้องสร้างบน main thread ที่มี event loop → สร้างใน creation closure ของ `run_native`
- เก็บ `TrayIcon` ไว้ใน `DockApp` (ถ้าโดน drop ไอคอนจะหายทันที)
- อ่าน event ใน `update()` ด้วย `MenuEvent::receiver().try_recv()`
- เมนู: เปิดไฟล์ config / รีโหลด config / ☐ เปิดพร้อม Windows / เกี่ยวกับ / ออก

### 6.15 ของเล็กๆ ที่ต้องมี

- **single_instance.rs:** `CreateMutexW(null, true, "Local\\HaumeaDock.SingleInstance")` แล้วเช็ก `GetLastError() == ERROR_ALREADY_EXISTS` → ออกทันที
- **autostart.rs:** เขียน/ลบค่า `HaumeaDock` ใน `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` เป็น path ของ exe ใส่เครื่องหมายคำพูด
- **ซ่อนตอนแอปเต็มจอ:** foreground window มี rect เท่ากับ rect ของจอ (ไม่ใช่ work area) และ class ไม่ใช่ `Progman`/`WorkerW` → `ViewportCommand::Visible(false)`
- **Explorer รีสตาร์ท:** ฟัง message `TaskbarCreated` (`RegisterWindowMessageW`) → สร้าง tray icon ใหม่ + คำนวณ work area ใหม่

---

## 7. หลักการเขียนโค้ด

1. **`unsafe` อยู่ใน `platform/windows/` เท่านั้น** และทุกบล็อก `unsafe` ต้องมีคอมเมนต์ `// SAFETY:` อธิบายว่าทำไมปลอดภัย
2. **ทุก handle ของ Win32 ห่อด้วย RAII** ห้ามเรียก `DestroyIcon`/`DeleteObject`/`CloseHandle` เองกระจัดกระจาย

   ```rust
   pub struct OwnedIcon(pub HICON);
   impl Drop for OwnedIcon {
       fn drop(&mut self) {
           // SAFETY: เราเป็นเจ้าของ HICON นี้ และ drop แค่ครั้งเดียว
           unsafe { let _ = DestroyIcon(self.0); }
       }
   }
   ```
   ระวัง: ไอคอนที่ได้จาก `WM_GETICON`/`GetClassLongPtrW` **ไม่ใช่ของเรา** ห้าม Destroy → ใช้ `CopyIcon` ก่อนแล้วค่อยห่อ
3. **ห้าม `unwrap()`/`expect()` ในโค้ด runtime** (ยกเว้นตอนเริ่มโปรแกรมที่ fail แล้วควรออก) โดยเฉพาะใน callback ของ Win32
4. **ฟังก์ชันที่ตัดสินใจเป็น pure function** (filter, reconcile, command, layout) ไม่มี side effect → เทสต์ได้โดยไม่ต้องมี Windows
5. **ตัวเลขดีไซน์อยู่ใน `theme.rs` ที่เดียว**
6. **รัน `cargo clippy -- -D warnings` และ `cargo fmt` ก่อน commit ทุกครั้ง**
7. **Git:** หนึ่ง commit ต่อหนึ่งงานย่อย, หนึ่ง branch ต่อหนึ่งเฟส, merge เมื่อผ่านเงื่อนไข "เสร็จเมื่อ" ของเฟสนั้น

---

## 8. การจัดการ error

| ชั้น | ใช้อะไร | ทำอะไรเมื่อ error |
|---|---|---|
| platform | `thiserror` → `PlatformError { Win32(windows::core::Error), AccessDenied, NotFound, ... }` | คืน `Err` ไม่ panic |
| core | `thiserror` → `ConfigError` ฯลฯ | คืน `Err` |
| app / main | `anyhow` | log + ใช้ค่าสำรอง (fallback) ให้โปรแกรมรันต่อได้ |

หลักการ: **Dock ต้องไม่ crash เพราะแอปอื่น** หน้าต่างไหนอ่านข้อมูลไม่ได้ก็ข้ามไป ไอคอนไหนโหลดไม่ได้ก็ใช้ตัวอักษรแทน คลิกแล้ว activate ไม่ได้ก็ log ไว้

ตั้ง panic hook ใน `main.rs` ให้เขียน panic message + backtrace ลงไฟล์ log ก่อนออก (เพราะ release build ไม่มี console)

---

## 9. การ debug

### 9.1 Log

- **debug build มี console, release ไม่มี:**
  ```rust
  #![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
  ```
- ใช้ `log` macro ทุกที่: `error!` สิ่งที่พัง, `warn!` สิ่งที่ fallback, `info!` เหตุการณ์สำคัญ (เปิด/ปิดแอป, โหลด config), `debug!` รายละเอียด, `trace!` ทุก event จาก hook
- คุมระดับ log ด้วย `RUST_LOG=haumea_dock=debug` (ตอนรันจาก terminal) หรือ `log_level = "debug"` ใน config
- release: เขียนลง `%APPDATA%\HaumeaDock\logs\haumeadock.log` เก็บย้อนหลัง 3 ไฟล์ ไฟล์ละไม่เกิน 1 MB
- log ต้องมีชื่อ thread ด้วย จะได้รู้ว่า event มาจาก thread ไหน

### 9.2 เครื่องมือในตัวโปรแกรม

| คำสั่ง | ทำอะไร | ใช้ debug อะไร |
|---|---|---|
| `haumea-dock --dump-windows` | พิมพ์ทุกหน้าต่างระดับบนสุดเป็นตาราง: HWND, class, title, pid, exe, ex_style (hex), cloaked และผล filter พร้อมเหตุผล แล้วออก | "ทำไมแอป X ไม่ขึ้น" / "ทำไมมีหน้าต่างแปลกๆ ขึ้นมา" |
| `haumea-dock --debug` | เปิดหน้าต่าง debug panel แยกต่างหาก | ดู state สด |
| `haumea-dock --fake` | ใช้ `FakePlatform` แทน Win32 | พัฒนา/ดู UI บน Linux หรือโดยไม่มีแอปจริง |
| `haumea-dock --config <path>` | ใช้ config ไฟล์อื่น | ทดสอบ config พัง/แปลกๆ |

**Debug panel แสดง:**
- รายการ `DockItem` ทั้งหมด: key, หน้าต่างที่ผูกอยู่, active, ไอคอนโหลดแล้วหรือยัง
- หน้าต่างที่ถูกกรองทิ้ง + เหตุผล
- จำนวน event ต่อวินาทีจาก hook, เวลาที่ใช้ reconcile ล่าสุด (µs), เวลาวาดเฟรม
- จำนวน GDI object และ USER object ของ process (`GetGuiResources`) → ถ้าค่อยๆ เพิ่ม = มี handle leak
- ขนาด IconCache, จำนวน pending
- ตำแหน่ง/ขนาดหน้าต่าง Dock, work area, DPI scale

### 9.3 เครื่องมือภายนอก

| เครื่องมือ | ใช้ทำอะไร |
|---|---|
| **Spy++** (มากับ Visual Studio) หรือ **WinSpy++** | ดู class, style, owner ของหน้าต่างจริง เทียบกับผลของ `--dump-windows`, ดู message ที่หน้าต่างได้รับ |
| **AccEvent** (Windows SDK) | ดูว่ามี WinEvent อะไรยิงออกมาบ้าง ตอน debug hook |
| **System Informer** / **Process Explorer** | ดู GDI/USER handles, thread, CPU ของ Dock |
| **Task Manager** แท็บ Details → เพิ่มคอลัมน์ "GDI objects" | วิธีเช็ก leak ที่ง่ายที่สุด |
| **WinDbg** / debugger ใน VS Code (`codelldb` หรือ `cppvsdbg`) | debug crash ใน unsafe code |
| **cargo flamegraph** หรือ **Windows Performance Analyzer** | หาว่า CPU หมดไปกับอะไร |

### 9.4 ขั้นตอน debug ตามอาการ

**"แอป X ไม่ขึ้นบน Dock" / "มีปุ่มแปลกๆ ขึ้นมา"**
1. รัน `--dump-windows` หาหน้าต่างของแอป X ดูเหตุผลที่ถูกกรอง
2. เปิด Spy++ ดู style จริงของหน้าต่างนั้น
3. แก้กติกาใน `filter.rs` แล้ว**เพิ่ม test case** ด้วย `RawWindow` ที่ copy ค่ามาจาก dump (กันบั๊กกลับมาอีก)

**"แอปเดียวกันแยกเป็นหลายปุ่ม" / "หลายแอปรวมเป็นปุ่มเดียว"**
1. ดู `AppKey` ใน debug panel
2. ถ้าเป็นแอป Store → เช็ก `uwp.rs`
3. ถ้า path ต่างกันแค่ตัวพิมพ์เล็ก/ใหญ่ → normalize path ให้เป็นตัวเล็กก่อนสร้าง key

**"คลิกแล้วไม่สลับหน้าต่าง"**
1. ดู log ว่า `SetForegroundWindow` คืน false หรือเปล่า
2. ถ้าใช่ → ฟอลแบ็กด้วย `SendInput` ทำงานไหม
3. ถ้าแอปเป้าหมายรันเป็น admin แต่ Dock ไม่ใช่ → Windows ไม่ยอมให้สลับ (UIPI) — เป็นข้อจำกัด ให้ log เตือน

**"Dock แย่งโฟกัส / พิมพ์อยู่แล้วคลิก Dock ตัวพิมพ์หาย"**
1. Spy++ เช็กว่ามี `WS_EX_NOACTIVATE` จริงไหม
2. ถ้า eframe/winit ตั้ง style ทับหลังเรา → ย้ายการตั้ง style ไปทำหลังเฟรมแรก (ใน `update` ครั้งแรก)

**"คลิกตรงขอบ Dock แล้วไม่ทะลุ"**
1. debug panel ดูขนาด region เทียบกับขนาดหน้าต่าง (หน่วย physical px)
2. ส่วนใหญ่เกิดจากลืมคูณ DPI scale

**"ภาพเบลอที่ DPI 125%/150%"**
→ manifest ไม่ได้ฝัง หรือไม่ใช่ PerMonitorV2: เช็กใน Task Manager แท็บ Details คอลัมน์ "DPI Awareness"

**"พื้นหลังเป็นสีดำแทนที่จะโปร่งใส"**
→ เช็ก `clear_color` คืน `[0,0,0,0]`, `with_transparent(true)` และลองเปลี่ยน renderer ระหว่าง `glow` กับ `wgpu`

**"RAM/GDI เพิ่มขึ้นเรื่อยๆ"**
1. ดูคอลัมน์ GDI objects ใน Task Manager ขณะเปิด-ปิดแอปซ้ำๆ
2. ถ้าเพิ่ม → leak ใน `icon_extract.rs` เกือบแน่นอน เช็กว่าทุก handle ผ่าน RAII
3. ถ้า RAM เพิ่มแต่ GDI ไม่เพิ่ม → เช็กว่า IconCache มีลิมิตไหม และไม่ได้ `load_texture` ซ้ำทุกเฟรม

**"CPU สูงตอนไม่ได้ทำอะไร"**
1. debug panel ดู fps: ถ้าวาดต่อเนื่อง → มีที่ไหนเรียก `request_repaint()` ทุกเฟรม (เช่น แอนิเมชันที่ไม่จบ)
2. ดู event/วินาทีจาก hook: ถ้าสูงมาก → ตัวกรอง `OBJID_WINDOW` ไม่ทำงาน

**"โปรแกรมปิดตัวเองเฉยๆ"**
→ เปิดไฟล์ log ดู panic message (จาก panic hook) ถ้าไม่มีอะไรเลย → crash ใน unsafe: รันใน debugger แล้วดู call stack

---

## 10. การทดสอบ

### 10.1 Unit test (รันบน Linux ได้)

| ไฟล์ | ทดสอบอะไร |
|---|---|
| `filter_tests.rs` | หน้าต่างแต่ละแบบ (มี owner, tool window, cloaked, APPWINDOW ที่มี owner, ไม่มีชื่อ) ได้ผลถูก + เหตุผลถูก |
| `reconcile_tests.rs` | pinned + running รวมกันถูก, ลำดับไม่กระโดด, แอปปิดแล้วหาย, หลายหน้าต่างรวมเป็นปุ่มเดียว, active ถูกตัว |
| `command` tests | ตารางในข้อ 6.7 ครบทุกแถว |
| `config_tests.rs` | ไฟล์ปกติ, ไฟล์ขาด key, สีผิดรูปแบบ, ไฟล์พัง, round-trip (save แล้ว load ได้ค่าเดิม) |
| `layout` tests | ขนาด/ตำแหน่งที่ DPI 100/125/150%, taskbar อยู่ด้านล่าง/บน/ซ้าย |

### 10.2 Integration test (ต้องรันบน Windows)
- `enumerate` ต้องเจอหน้าต่างของตัวเองที่สร้างขึ้นในเทสต์
- `icon_extract` จาก `C:\Windows\explorer.exe` ต้องได้ภาพขนาดถูก และ alpha ไม่เป็น 0 ทั้งหมด
- ดึงไอคอน 1,000 ครั้งแล้ว GDI object count ต้องไม่เพิ่ม (เทสต์ leak)

### 10.3 Checklist ทดสอบด้วยมือ (ก่อนปิดแต่ละเฟส)

- [ ] เปิด/ปิด Notepad → ปุ่มขึ้นและหายภายใน 100 ms
- [ ] Chrome 3 หน้าต่าง → เป็นปุ่มเดียว คลิกแล้ววนสลับได้
- [ ] แอป Store (Calculator, Settings) → แยกปุ่มกันถูก มีไอคอน
- [ ] แอปที่รันแบบ admin → ขึ้นปุ่ม ไม่ crash
- [ ] หน้าต่างที่ถูกย่อ → คลิกแล้วคืนขนาด
- [ ] กำลังพิมพ์ใน Notepad แล้วคลิกแอปอื่นบน Dock → ไม่มีตัวอักษรหาย Dock ไม่แย่งโฟกัส
- [ ] คลิกพื้นที่ข้างแคปซูล → คลิกโดนหน้าต่างข้างล่าง
- [ ] DPI 100% / 125% / 150% → ไม่เบลอ ตำแหน่งถูก
- [ ] Taskbar ซ่อนอัตโนมัติ / อยู่ด้านบน / อยู่ด้านซ้าย → Dock อยู่ตำแหน่งที่ควร
- [ ] เปิดเกม/วิดีโอเต็มจอ → Dock ซ่อน, ออกจากเต็มจอ → Dock กลับมา
- [ ] Restart Explorer (Task Manager) → Dock ยังทำงาน tray icon กลับมา
- [ ] Virtual desktop: สลับ desktop → แสดงเฉพาะแอปของ desktop นั้น (ผ่าน cloaked)
- [ ] เปิดโปรแกรมซ้อนสองครั้ง → ตัวที่สองปิดไปเอง
- [ ] แก้ config ระหว่างรัน → Dock อัปเดตเอง
- [ ] ใส่ config พังๆ → โปรแกรมยังเปิดได้ ไฟล์เดิมถูกเก็บเป็น `.broken`
- [ ] ปล่อยรันทิ้งไว้ 8 ชั่วโมง → RAM และ GDI ไม่เพิ่ม

---

## 11. แผนงานทีละเฟส

### เฟส 0: วางโครงโปรเจกต์ (½ วัน)
- [x] สร้างโครงโฟลเดอร์ตามข้อ 4 (ไฟล์ว่างพร้อม `mod`)
- [x] `Cargo.toml`, `build.rs` + manifest PerMonitorV2
- [x] `logging.rs`, panic hook, `cli.rs`
- [x] trait `Platform` + `FakePlatform`
- [x] GitHub Actions: `ci.yml` (fmt, clippy, test บน Linux + Windows) และ `release.yml` (มีแล้ว ข้ามเองจนกว่าจะมี `Cargo.toml`)
- [x] ใส่ไฟล์ license ของฟอนต์ไว้ที่ `assets/fonts/Inter-OFL.txt` และ `assets/fonts/NotoSansThai-OFL.txt` (ดู `THIRD_PARTY_NOTICES.md`)

**เสร็จเมื่อ:** `cargo run -- --fake` เปิดหน้าต่างว่างได้, CI เขียว

### เฟส 1: หน้าตา Dock (1–2 วัน)
- [x] `theme.rs`, `fonts.rs`
- [x] `dock.rs` + `button.rs` วาดตามสเปกข้อ 2 ทุกจุด ใช้ข้อมูลจาก `FakePlatform`
- [x] `clock.rs`
- [x] `layout.rs` + ย้ายหน้าต่างไปกลางจอด้านล่าง
- [x] แอนิเมชัน hover และจุดสถานะ

**เสร็จเมื่อ:** วางภาพหน้าจอเทียบกับดีไซน์แบบที่ 2 แล้วตรงกัน, CPU ตอนว่างประมาณ 0%
**debug ที่ใช้:** `--fake`, debug panel ส่วน fps/ขนาดหน้าต่าง

### เฟส 2: เชื่อมกับหน้าต่างจริง (2 วัน)
- [x] `handles.rs` (RAII wrapper ทั้งหมด) ← ทำก่อนอย่างอื่น
- [x] `enumerate.rs`, `process.rs`
- [x] `filter.rs` + test (ทำไปแล้วในเฟส 1 เพื่อให้ `--fake` แสดงข้อมูลได้)
- [x] `reconcile.rs` + test (ทำไปแล้วในเฟส 1)
- [x] `--dump-windows`
- [x] polling ทุก 1 วินาที (ชั่วคราว)

**เสร็จเมื่อ:** แอปที่ขึ้นบน Dock ตรงกับที่ขึ้นบน taskbar ของ Windows (ยกเว้นแอป Store)
**debug ที่ใช้:** `--dump-windows` + Spy++

### เฟส 3: ไอคอนจริง (2 วัน)
- [x] `icon_extract.rs` + integration test เรื่อง leak
- [x] `icon_thread.rs` + `ui/icons.rs` (IconCache)
- [x] fallback ตัวอักษรในวงกลม

**เสร็จเมื่อ:** ไอคอนคม ไม่มีขอบดำ/ขาว ที่ DPI 150%, GDI ไม่เพิ่มหลังเปิดปิดแอป 50 ครั้ง
**debug ที่ใช้:** Task Manager คอลัมน์ GDI objects, debug panel ส่วน IconCache

### เฟส 4: การใช้งาน + ทำตัวเป็น Dock จริง (3 วัน) ← ยากสุด
- [x] `command.rs` + test ตามตาราง 6.7 (วนหน้าต่างตามลำดับ id ที่คงที่ ไม่ใช่ z-order)
- [x] `activate.rs` (รวม fallback SendInput)
- [x] `dock_window.rs`: NOACTIVATE, TOOLWINDOW, region, คงความเป็น topmost
- [x] `events.rs`: SetWinEventHook + dirty flag + debounce, ลด polling เหลือ 2 วินาที
- [x] tooltip + เมนูคลิกขวา (viewport ย่อย) — ยังต้องลองด้วยมือ
- [x] `uwp.rs` (AUMID เป็น key + ไอคอนจาก shell:AppsFolder)
- [x] ซ่อนตอนแอปเต็มจอ — ยังต้องลองด้วยมือ

**เสร็จเมื่อ:** ผ่าน checklist 10.3 ทุกข้อที่เกี่ยวกับการคลิก โฟกัส และแอป Store
**debug ที่ใช้:** AccEvent, Spy++, log ระดับ trace

### เฟส 5: Config, tray และของเสริม (2 วัน)
- [x] `config.rs` + test (atomic write, `.broken`, hot reload) + ปักหมุดแอป Store ด้วย `aumid`
- [x] ปักหมุด/เลิกปักหมุดจากเมนูคลิกขวา — ยังต้องลองด้วยมือ
- [x] ลากเพื่อเรียงลำดับ (เฉพาะแอปที่ปักหมุด) — ยังต้องลองด้วยมือ
- [x] `tray.rs`, `autostart.rs`, `single_instance.rs` — เมนู tray ยังต้องลองด้วยมือ
- [x] รับมือ Explorer รีสตาร์ท: `tray-icon` จัดการ `TaskbarCreated` เอง + work area คำนวณใหม่ทุกเฟรม — ยังต้องลองด้วยมือ

**เสร็จเมื่อ:** ผ่าน checklist 10.3 ครบทุกข้อ

### เฟส 6: เก็บงานและปล่อย (1–2 วัน)
- [ ] เทสต์ 8 ชั่วโมงเรื่อง leak — มีสคริปต์แล้ว: `scripts\soak.ps1 -Hours 8 -Churn` (ยังไม่ได้รัน)
- [x] วัดค่าตามตารางเป้าประสิทธิภาพในข้อ 1 (release, 30 พ.ย. 2026): เปิดโปรแกรมถึงเฟรมแรก 129 ms ✓, CPU ว่าง ~0.05% ✓, ปิดแอปแล้ว Dock อัปเดต median 78 ms / max 108 ms ✓~, GDI/USER คงที่หลังเปิดปิด 20 รอบ ✓, RAM 55.7 MB private ✗ (เป้า 40 MB; ส่วนใหญ่เป็น OpenGL driver)
- [x] ไอคอนโปรแกรม (`src/icon_art.rs` → `cargo run --example make_icon`), README พร้อมภาพหน้าจอ, ส่วน "ปัญหาที่รู้อยู่แล้ว"
- [ ] ปล่อย release: ตั้ง `version` ใน `Cargo.toml` → commit → `git tag v0.1.0 && git push origin v0.1.0` แล้ว `release.yml` จะ build, สร้างรายการ license ของ crate ด้วย cargo-about, แพ็ก zip + SHA256 และสร้าง GitHub Release ให้เอง (tag ที่มี `-` เช่น `v0.1.0-beta.1` จะเป็น pre-release)

**รวมโดยประมาณ:** 12–14 วันทำงาน

---

## 12. ปัญหาที่น่าจะเจอและวิธีแก้

| ปัญหา | สาเหตุ | วิธีแก้ |
|---|---|---|
| `SetForegroundWindow` คืน false | Windows กันแอปแย่งโฟกัส | Dock ได้ input ล่าสุดตอนคลิกอยู่แล้ว ถ้ายังไม่ได้ใช้ SendInput กด ALT จำลอง |
| สลับไปแอป admin ไม่ได้ | UIPI: process ระดับต่ำกว่าคุม process admin ไม่ได้ | ข้อจำกัดของระบบ log เตือน (หรือให้ผู้ใช้รัน Dock แบบ admin เอง) |
| พื้นโปร่งใสกลายเป็นสีดำ | renderer/driver | `clear_color` โปร่งใส + ลองสลับ glow/wgpu |
| tooltip/เมนูถูกตัด | อยู่นอก window region | ใช้ viewport ย่อย หรือขยาย region ชั่วคราว |
| eframe ตั้ง window style ทับของเรา | winit จัดการ style เอง | ตั้ง style หลังเฟรมแรก และเช็กซ้ำตอน resize |
| หน้าต่าง topmost อื่นทับ Dock | หลายตัวแข่งกันเป็น topmost | `SetWindowPos(HWND_TOPMOST)` ซ้ำตอน foreground เปลี่ยน |
| Hook ยิง event ถี่มากจน CPU ขึ้น | `EVENT_OBJECT_*` ยิงจากทุก control | กรอง `OBJID_WINDOW` + bounded channel + debounce |
| ไอคอนขอบดำ/ขาว | ไม่ได้จัดการ premultiplied alpha หรือไอคอนเก่าไม่มี alpha | ใช้ `from_rgba_premultiplied` + สร้าง alpha จาก mask |
| GDI leak | ลืม DeleteObject/DestroyIcon | RAII ทุก handle + เทสต์ leak |
| ไอคอนจาก WM_GETICON หายไปเฉยๆ | ไม่ใช่ของเรา แต่เราดันไป Destroy | `CopyIcon` ก่อนห่อด้วย RAII |
| `WM_GETICON` ค้าง | แอปเป้าหมายไม่ตอบ (hung) | `SendMessageTimeoutW` + `SMTO_ABORTIFHUNG` |
| แอป Store รวมเป็นปุ่มเดียว | ทุกตัวเป็น ApplicationFrameHost | ใช้ AUMID (ข้อ 6.4) |
| ตำแหน่ง Dock เพี้ยนหลังเปลี่ยนจอ/ความละเอียด | work area เปลี่ยน | เช็กซ้ำทุก 2 วินาที |
| Virtual desktop แสดงแอปของทุก desktop | ไม่ได้เช็ก cloaked | ใช้ `DWMWA_CLOAKED` (มีแล้วใน filter) |

---

## 13. ความเสี่ยงและทางเลือกสำรอง

| ความเสี่ยง | โอกาส | ทางสำรอง |
|---|---|---|
| egui/winit คุมหน้าต่างได้ไม่ละเอียดพอ (style, region, viewport ย่อย) | กลาง | สร้างหน้าต่าง Dock เองด้วย Win32 แล้ววาดด้วย Direct2D หรือใช้ `softbuffer` + `tiny-skia` (ควบคุมได้ 100% แต่โค้ดเยอะขึ้น) |
| เงาของแคปซูลจำเป็นจริงๆ แต่ region ตัดเงา | ต่ำ | ไม่ใช้ region แต่ใช้ `WS_EX_LAYERED` + `UpdateLayeredWindow` (per-pixel alpha คลิกทะลุส่วนโปร่งใสได้เอง) |
| API ของ eframe เปลี่ยนเวอร์ชัน | สูง | ล็อกเวอร์ชันใน `Cargo.lock`, อัปเกรดเป็นเฟสแยก |
| แอป Store ซับซ้อนเกินคาด | กลาง | v1 ยอมให้ใช้ไอคอนเล็กจาก WM_GETICON ไปก่อน |

---

## ภาคผนวก: ลำดับที่แนะนำ

1. เฟส 0 → 1 ทำบนเครื่อง Arch ได้เลยด้วย `--fake`
2. เฟส 2 → 3 ย้ายมาทำบน Windows (จุดที่เริ่มใช้งานได้จริง)
3. เฟส 4 ใช้เวลามากสุด ทำทีละข้อและเทสต์ตาม checklist ทุกครั้ง
4. เฟส 5 → 6 เก็บงานและปล่อย
