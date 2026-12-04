# TusTran

[![Build](https://github.com/MrTus97/TusTrans/actions/workflows/build.yml/badge.svg)](https://github.com/MrTus97/TusTrans/actions/workflows/build.yml)
[![Release](https://img.shields.io/github/v/release/MrTus97/TusTrans)](https://github.com/MrTus97/TusTrans/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-green)](LICENSE)

**Bôi đen chữ ở bất kỳ đâu trên Windows, bấm Alt+F1, đọc bản dịch Anh ⇄ Nhật ⇄ Việt ngay cạnh con trỏ.**

**Chữ trong ảnh không bôi đen được? Bấm Alt+F2, kéo chuột chọn vùng là có bản dịch.**

*A tiny Windows tool: select text anywhere, press Alt+F1, and read the English / Japanese / Vietnamese translation in a popup. For text inside images, press Alt+F2 and drag over it (OCR).*

![TusTran: bôi đen rồi bấm Alt+F1 để dịch](docs/images/demo.gif)

## Tính năng

- **Dịch ở mọi ứng dụng:** trình duyệt, Word, Excel, PDF, Teams, Slack, IDE... Ứng dụng nào bôi đen và copy được chữ thì dịch được.
- **Chế độ tự động (Alt+F12):** khỏi bấm phím tắt, chỉ cần bôi đen (kéo chuột, nhấp đúp, Shift+click) là popup hiện ra.
- **Dịch chữ trong ảnh (Alt+F2):** chữ không bôi đen được (ảnh chụp, video, slide, game...) thì bấm Alt+F2, kéo chuột chọn vùng. Tool đọc chữ bằng OCR có sẵn của Windows rồi dịch. Đọc được tiếng Anh, tiếng Nhật; tiếng Việt thì bấm một nút trong Cài đặt để cài thêm Tesseract. Miễn phí, không cần API key, ảnh không gửi đi đâu.
- **Tự nhận diện ngôn ngữ:** chữ tiếng Anh hoặc tiếng Nhật được dịch sang tiếng Việt; chữ tiếng Việt được dịch sang tiếng Nhật. Đổi được trong Cài đặt, hoặc chọn lại ngay trên popup.
- **Nhẹ:** một file `.exe` chưa tới 600 KB, dùng ít RAM, không cần cài .NET, Java hay thư viện nào khác.
- **Không đụng clipboard:** nội dung bạn đã copy trước đó được trả lại sau khi dịch.
- **Portable:** giải nén là chạy. Cài đặt nằm luôn trong thư mục, mang sang máy khác vẫn còn.

![Chế độ tự động: chỉ cần bôi đen](docs/images/auto-mode.gif)

![Dịch chữ trong ảnh: bấm Alt+F2, kéo chuột chọn vùng có chữ, popup hiện bản dịch](docs/images/ocr.gif)

## Tải về và sử dụng

### 1. Tải

Tải file **[TusTran-portable.zip](https://github.com/MrTus97/TusTrans/releases/latest/download/TusTran-portable.zip)** (bản mới nhất), hoặc xem các bản khác ở trang [Releases](https://github.com/MrTus97/TusTrans/releases).

Yêu cầu: Windows 10 (bản 1607 trở lên) hoặc Windows 11, 64-bit, có mạng Internet.

### 2. Giải nén và chạy

1. **Chuột phải file zip → Properties → tích “Unblock” → OK.** Làm bước này *trước khi* giải nén thì Windows sẽ không hiện cảnh báo khi chạy.
2. Giải nén ra một thư mục bạn có quyền ghi, ví dụ `D:\Tools\TusTran`. Đừng đặt trong `C:\Program Files`.
3. Chạy `TusTran.exe`. Icon **文** xuất hiện ở khay hệ thống (góc phải thanh taskbar).

> **Windows hiện “Windows protected your PC”?** File chưa có chữ ký số (chứng chỉ ký số tốn phí hằng năm), nên Windows cảnh báo với mọi file tải từ mạng về. Bấm **More info → Run anyway**. Mã nguồn được công khai ở đây, bạn có thể đọc hoặc [tự build](#tự-build-từ-mã-nguồn) nếu muốn chắc chắn.

### 3. Dùng

| Thao tác | Kết quả |
| --- | --- |
| Bôi đen chữ, bấm **Alt+F1** | Popup hiện bản dịch |
| **Alt+F12** | Bật/tắt chế độ tự động: chỉ cần bôi đen là dịch |
| **Alt+F2**, kéo chuột chọn vùng | Đọc chữ trong vùng đó (OCR) rồi dịch. Esc hoặc chuột phải để hủy |
| **Chuột phải icon 文** | Mở menu: mở cửa sổ dịch, dịch chữ trong ảnh, bật/tắt tự động dịch, tạm tắt, Cài đặt, mở thư mục cấu hình và log, thoát |

Trong **Cài đặt** bạn có thể đổi các phím tắt (dịch, tự động dịch, dịch chữ trong ảnh), ngôn ngữ đích, cỡ chữ, độ rộng popup, bật **Khởi động cùng Windows**, xem engine OCR nào dùng được và **cài Tesseract** để đọc chữ tiếng Việt trong ảnh...

![Cửa sổ Cài đặt](docs/images/settings.png)

### Dịch chữ trong ảnh (OCR)

Dùng khi chữ không bôi đen được: ảnh chụp màn hình, ảnh trong chat, video, slide đang trình chiếu, PDF scan, game, phần mềm khóa chọn chữ...

1. Bấm **Alt+F2** (hoặc chuột phải icon 文 → *Dịch chữ trong ảnh*). Màn hình tối lại và đứng yên, phía trên có dòng hướng dẫn.
2. **Kéo chuột** quanh vùng có chữ. Vùng được chọn sáng lên, có viền xanh.
3. Thả chuột: tool đọc chữ trong vùng đó rồi mở popup dịch như khi bôi đen. Ô chữ gốc sửa được nếu đọc sai; dòng dưới cùng của popup ghi engine đã đọc chữ, ví dụ *chữ đọc bằng Windows OCR (en-US)*.
4. Muốn hủy: bấm **Esc** hoặc **chuột phải**.

Nhiều dòng trong cùng một đoạn văn được tự nối lại thành một câu trước khi dịch. Tool tự chọn engine theo ngôn ngữ của chữ (hoặc theo *Ngôn ngữ nguồn* nếu bạn đã chọn cố định trong Cài đặt). Đổi phím Alt+F2 trong Cài đặt, mục **Dịch chữ trong ảnh (OCR)**; xóa ô phím tắt nếu không cần.

Chữ được đọc bằng **Windows OCR** có sẵn trong Windows 10/11: miễn phí, không cần API key, ảnh được đọc ngay trên máy và không gửi đi đâu, chỉ đoạn chữ đọc được mới được gửi đi dịch.

- **Tiếng Anh:** thường có sẵn.
- **Tiếng Nhật:** cần gói OCR tiếng Nhật. Mở PowerShell bằng quyền **Administrator** rồi chạy:

  ```powershell
  Add-WindowsCapability -Online -Name "Language.OCR~~~ja-JP~0.0.1.0"
  ```

- **Tiếng Việt:** Windows OCR không hỗ trợ, cần cài thêm Tesseract bằng một nút trong Cài đặt, xem [bên dưới](#đọc-chữ-tiếng-việt-cài-tesseract-bằng-một-nút).

Mục **Dịch chữ trong ảnh (OCR)** trong Cài đặt cho biết engine nào đang dùng được. Chữ Hán nhỏ có thể bị đọc sai (ví dụ 金 thành 全): sửa lại ở ô chữ gốc trên popup, hoặc phóng to trước khi chọn vùng.

#### Đọc chữ tiếng Việt (cài Tesseract bằng một nút)

Windows OCR không đọc được tiếng Việt, nên tool dùng thêm [Tesseract](https://github.com/tesseract-ocr/tesseract), engine OCR miễn phí, mã nguồn mở. Chỉ cần cài một lần:

1. Chuột phải icon 文 → **Cài đặt…** → mục **Dịch chữ trong ảnh (OCR)** → bấm **Cài Tesseract (đọc tiếng Việt)** → **Yes**.
2. Tool tải gói `TusTran-tesseract.zip` (khoảng 20 MB, có sẵn dữ liệu tiếng Việt) từ trang Releases, giải nén rồi chạy thử. Tiến độ hiện ngay cạnh nút. Không cần quyền Administrator, không có trình cài đặt nào chạy.
3. Xong: dòng trạng thái thành *Tesseract: Tiếng Việt* và nút đổi thành **Cài lại Tesseract**.

![Mục OCR trong Cài đặt sau khi cài Tesseract](docs/images/ocr-tesseract-installed.png)

Từ đó chữ tiếng Việt trong ảnh được đọc đủ dấu, kể cả nhiều dòng một lúc; dòng dưới cùng của popup ghi *chữ đọc bằng Tesseract (vie)*. Chữ tiếng Việt được dịch sang ngôn ngữ ở mục *Nếu text đã là ngôn ngữ đích* (mặc định tiếng Nhật), đổi được ngay trên popup.

![Đọc chữ tiếng Việt trong ảnh bằng Tesseract rồi dịch sang tiếng Nhật](docs/images/ocr-vietnamese.gif)

- **Cài vào đâu:** thư mục `tesseract` cạnh `TusTran.exe` (bản portable, mang sang máy khác vẫn dùng được) hoặc `%LOCALAPPDATA%\TusTran\tesseract`. Muốn gỡ thì xóa thư mục đó.
- **Máy không vào được GitHub:** tải [TusTran-tesseract.zip](https://github.com/MrTus97/TusTrans/releases/latest/download/TusTran-tesseract.zip) ở máy khác, chép vào cạnh `TusTran.exe`, rồi bấm nút trên: tool dùng file có sẵn, không tải lại.
- **Đã có Tesseract** (ví dụ bản cài của [UB Mannheim](https://github.com/UB-Mannheim/tesseract/wiki) có chọn ngôn ngữ Vietnamese): tool tự tìm ở thư mục cài mặc định; cài chỗ khác thì ghi đường dẫn vào `"tesseract_path"` trong `config.json`.
- **Chưa cài Tesseract** thì chữ tiếng Việt vẫn đọc được bằng engine tiếng Anh nhưng mất dấu, và popup nhắc cài Tesseract.

### Lưu ý

- **Quyền riêng tư:** đoạn chữ bạn dịch được gửi đến Google Translate. Không có dữ liệu nào khác được gửi đi; ảnh vùng chọn khi dịch chữ trong ảnh chỉ được đọc trên máy. Đừng dịch thông tin mật.
- **Engine dịch hiện tại** dùng endpoint miễn phí, không chính thức của Google. Nếu dịch quá nhiều trong thời gian ngắn, Google có thể tạm chặn (lỗi 429). Đợi một lúc là dùng lại được.
- **Phần mềm diệt virus của công ty** có thể chặn tool vì tool đọc thao tác chuột và gửi Ctrl+C để lấy chữ đang bôi đen. Khi đó cần bộ phận IT cho phép.
- **Nơi lưu cài đặt:** `config.json` và file log `tustran.log` nằm ngay trong thư mục của tool. Xóa `config.json` thì tool chuyển sang lưu ở `%APPDATA%\TusTran`.
- **Gỡ bỏ:** vào Cài đặt tắt *Khởi động cùng Windows*, thoát tool, rồi xóa thư mục. Không có gì cài vào hệ thống.

## Tự build từ mã nguồn

Phần này dành cho người muốn sửa hoặc thêm chức năng.

### Cài Rust (một lần)

Không cần quyền Admin, không cần Visual Studio. Mở PowerShell:

```powershell
$dl = "$env:TEMP\rustup-init.exe"
Invoke-WebRequest https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe -OutFile $dl
& $dl -y --default-host x86_64-pc-windows-gnu --default-toolchain stable --profile minimal
```

Lệnh trên cài Rust vào `%USERPROFILE%\.cargo` và `%USERPROFILE%\.rustup` (khoảng 300–500 MB). Mở terminal mới để lệnh `cargo` có hiệu lực. Gỡ bằng `rustup self uninstall`.

Máy đã có Visual Studio Build Tools thì dùng bộ công cụ MSVC mặc định cũng được. Code build được với cả hai.

### Build, chạy, test

```powershell
git clone https://github.com/MrTus97/TusTrans.git
cd TusTrans
cargo build --release
.\target\release\tustran.exe
cargo test
```

### Đóng gói bản portable

```powershell
powershell -ExecutionPolicy Bypass -File scripts\package.ps1
```

Lệnh này tạo `dist\TusTran\` (gồm `TusTran.exe`, `config.json`, `HUONG-DAN.txt`, `LICENSE.txt`) và file `dist\TusTran-portable.zip`. Chạy lại lệnh này không ghi đè `config.json` đã có trong `dist\TusTran\`.

### Cấu trúc thư mục

```text
TusTrans/
├── src/                    Mã nguồn Rust
│   ├── engines/            Các engine dịch (thêm engine mới ở đây)
│   ├── ocr/                Đọc chữ trong ảnh (Windows OCR, Tesseract, cài Tesseract)
│   └── ui/                 Popup, cửa sổ Cài đặt, khay hệ thống, thông báo
├── assets/app.manifest     Manifest Windows (giao diện mới, DPI, UTF-8)
├── packaging/HUONG-DAN.txt Hướng dẫn đi kèm bản portable
├── scripts/package.ps1     Script build và đóng gói portable
├── scripts/package-tesseract.ps1  Đóng gói Tesseract tiếng Việt (TusTran-tesseract.zip)
├── docs/images/            Ảnh và GIF minh họa cho README
├── .github/workflows/      GitHub Actions: build, test, phát hành
├── build.rs                Nhúng manifest vào file exe
└── Cargo.toml
```

### Kiến trúc code

App dùng control gốc của Windows (Win32), không dùng framework đồ họa. Mọi request mạng đi qua WinHTTP có sẵn trong Windows, nên tự theo proxy và chứng chỉ của hệ thống. Mỗi lúc chỉ chạy được một bản: mở bản thứ hai sẽ báo "đang chạy rồi".

| File | Nhiệm vụ |
| --- | --- |
| `src/main.rs`, `src/app.rs` | Khởi động, cửa sổ ẩn, icon khay, vòng lặp message |
| `src/hotkey.rs` | Phím tắt toàn cục (dịch, bật/tắt tự động, OCR) và luồng lấy chữ |
| `src/autoselect.rs` | Chế độ tự động: mouse hook nhận biết thao tác bôi đen |
| `src/capture.rs`, `src/clipboard.rs` | Gửi Ctrl+C, đọc chữ, sao lưu và trả lại clipboard |
| `src/ui/popup.rs` | Popup dịch |
| `src/ui/snip.rs` | Màn hình chọn vùng để OCR |
| `src/ui/settings.rs` | Cửa sổ Cài đặt |
| `src/ui/toast.rs`, `src/ui/tray.rs` | Thông báo nhỏ khi bật/tắt; icon và menu ở khay |
| `src/translator.rs` | Chạy engine ở luồng phụ, lưu tạm 300 bản dịch gần nhất |
| `src/engines/` | Các engine dịch; hiện có Google (không chính thức) |
| `src/config.rs` | Đọc/ghi `config.json`, chế độ portable |
| `src/http.rs` | Gọi HTTPS qua WinHTTP |
| `src/ocr/` | OCR: Windows OCR qua WinRT, Tesseract (tùy chọn) và nút cài Tesseract, ghép dòng thành đoạn |
| `src/langdetect.rs` | Nhận diện Anh / Nhật / Việt theo ký tự |
| `src/win32.rs` | Khai báo các hàm Windows mà app dùng |

### Thêm engine dịch mới

Ví dụ engine offline, DeepL, Azure, Claude API hoặc một máy chủ của riêng bạn.

**1.** Tạo file `src/engines/my_engine.rs`:

```rust
use super::Engine;

pub const ID: &str = "my_engine";
pub const NAME: &str = "My Engine";
pub const DESCRIPTION: &str = "Mô tả ngắn, hiện trong cửa sổ Cài đặt.";

pub struct MyEngine {
    timeout_secs: u32,
}

impl MyEngine {
    pub fn new(timeout_secs: u32) -> MyEngine {
        MyEngine { timeout_secs }
    }
}

impl Engine for MyEngine {
    fn id(&self) -> &'static str { ID }
    fn name(&self) -> &'static str { NAME }

    /// `source`/`target` là "en", "ja" hoặc "vi" (`source` có thể là "auto").
    /// Hàm chạy ở luồng phụ nên được phép chặn. Thông báo lỗi hiện thẳng cho
    /// người dùng, nên viết bằng tiếng Việt.
    fn translate(&self, text: &str, source: &str, target: &str) -> Result<String, String> {
        // Gọi API qua crate::http::post(...), xem src/engines/google_free.rs làm mẫu.
        Err("Engine chưa được cài đặt.".to_string())
    }
}
```

**2.** Đăng ký engine trong `src/engines/mod.rs`:

```rust
pub mod my_engine;

pub const ENGINES: &[EngineInfo] = &[
    EngineInfo { id: google_free::ID, name: google_free::NAME, description: google_free::DESCRIPTION },
    EngineInfo { id: my_engine::ID, name: my_engine::NAME, description: my_engine::DESCRIPTION },
];

// trong hàm create():
match info(id).id {
    my_engine::ID => Arc::new(my_engine::MyEngine::new(timeout_secs)),
    _ => Arc::new(google_free::GoogleFree::new(timeout_secs)),
}
```

Engine mới sẽ tự xuất hiện trong Cài đặt. Tùy chọn riêng của engine đặt trong `config.json` → `"engines": {"my_engine": {...}}` và được truyền vào `create()` qua tham số `options`. **Đừng lưu API key hay token trong `config.json`.**

### Phát hành bản mới

1. Tăng `version` trong `Cargo.toml` và `assets/app.manifest`.
2. Tạo tag và đẩy lên:

   ```powershell
   git tag v0.3.0
   git push origin v0.3.0
   ```

GitHub Actions sẽ build, chạy test, đóng gói rồi đăng `TusTran-portable.zip` và gói Tesseract `TusTran-tesseract.zip` (do `scripts\package-tesseract.ps1` tạo, cần 7-Zip) lên trang Releases. Nút **Cài Tesseract** trong app tải gói này từ bản phát hành mới nhất, nên bản phát hành nào cũng phải có nó. Link tải ở đầu README luôn trỏ tới bản mới nhất.

## Đóng góp

Mọi đóng góp đều được hoan nghênh: báo lỗi hoặc đề xuất tính năng ở [Issues](https://github.com/MrTus97/TusTrans/issues), gửi code ở [Pull requests](https://github.com/MrTus97/TusTrans/pulls). Khi báo lỗi, vui lòng đính kèm file `tustran.log` trong thư mục của tool, nhớ xóa nội dung nhạy cảm trước khi gửi.

Code bạn đóng góp sẽ được phát hành theo cùng giấy phép của dự án.

## Giấy phép

TusTran là phần mềm mã nguồn mở, phát hành theo giấy phép **[MIT](LICENSE)**.

Bạn được tự do dùng, sao chép, sửa đổi, chia sẻ lại TusTran cho bất kỳ mục đích nào, miễn là giữ lại thông báo bản quyền và nội dung giấy phép trong file [LICENSE](LICENSE). Phần mềm được cung cấp “nguyên trạng”, không kèm bất kỳ bảo đảm nào.

TusTran không liên kết với Google. “Google Translate” là thương hiệu của Google LLC.
