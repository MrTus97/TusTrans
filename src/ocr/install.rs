//! One-click install of the Tesseract add-on, for reading Vietnamese.
//!
//! The add-on is TusTran-tesseract.zip, built by scripts\package-tesseract.ps1
//! from the official Windows build: tesseract.exe, the DLLs it needs and
//! vie.traineddata, under a top folder `tesseract\`. It is published next to
//! the portable zip on the GitHub release page. TusTran uses a copy placed
//! next to TusTran.exe (offline installs), else downloads it, then unzips it
//! with the tar.exe built into Windows. No installer, no admin rights: the
//! files go to a folder of TusTran's own, and deleting that folder removes them.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::tesseract;
use crate::win32::run_hidden;

pub const PACKAGE_FILE: &str = "TusTran-tesseract.zip";
const PACKAGE_HOST: &str = "github.com";
const PACKAGE_PATH: &str = "/MrTus97/TusTrans/releases/latest/download/TusTran-tesseract.zip";
pub const PACKAGE_PAGE: &str = "https://github.com/MrTus97/TusTrans/releases/latest";
/// Sanity limit for the download (the add-on is about 25 MB).
const MAX_PACKAGE_SIZE: u64 = 300 << 20;

pub enum Step {
    /// Bytes downloaded so far, and the total (0 if unknown).
    Downloading(u64, u64),
    Unpacking,
    Checking,
}

fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf))
}

/// Where the add-on goes: next to TusTran.exe in portable mode, so it travels
/// with the folder; otherwise %LOCALAPPDATA%\TusTran\tesseract (not the
/// roaming %APPDATA%: about 70 MB of program files).
pub fn install_dir() -> PathBuf {
    if crate::config::is_portable() {
        if let Some(dir) = exe_dir() {
            return dir.join("tesseract");
        }
    }
    local_install_dir().unwrap_or_else(|| crate::config::app_data_dir().join("tesseract"))
}

/// %LOCALAPPDATA%\TusTran\tesseract.
pub fn local_install_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("TusTran").join("tesseract"))
}

/// A TusTran-tesseract.zip placed next to TusTran.exe, if any.
pub fn local_package() -> Option<PathBuf> {
    exe_dir().map(|dir| dir.join(PACKAGE_FILE)).filter(|p| p.is_file())
}

/// Installs (or reinstalls) the add-on into `install_dir()`. Blocks for as
/// long as the download takes: run it on a worker thread. Errors are
/// user-facing (Vietnamese).
pub fn install(progress: &dyn Fn(Step)) -> Result<PathBuf, String> {
    let target = install_dir();
    let (package, downloaded) = match local_package() {
        Some(path) => (path, false),
        None => (download(progress)?, true),
    };
    let result = unpack(&package, &target, progress);
    if downloaded {
        let _ = std::fs::remove_file(&package);
    }
    result?;
    Ok(target)
}

fn download(progress: &dyn Fn(Step)) -> Result<PathBuf, String> {
    use std::io::Write;
    let path = std::env::temp_dir().join(format!("tustran-tesseract-{}.zip", std::process::id()));
    let mut file = std::fs::File::create(&path).map_err(|e| format!("Không tạo được file tạm {}: {e}", path.display()))?;
    let (mut done, mut write_error, mut last_step) = (0u64, None, 0u64);
    progress(Step::Downloading(0, 0));
    let status = crate::http::get(PACKAGE_HOST, PACKAGE_PATH, 30_000, &mut |chunk, total| {
        done += chunk.len() as u64;
        if done > MAX_PACKAGE_SIZE {
            write_error = Some("file tải về lớn bất thường".to_string());
            return false;
        }
        if let Err(e) = file.write_all(chunk) {
            write_error = Some(e.to_string());
            return false;
        }
        if done - last_step >= 256 * 1024 || done == total {
            last_step = done;
            progress(Step::Downloading(done, total));
        }
        true
    });
    drop(file);
    let fail = |message: String| {
        let _ = std::fs::remove_file(&path);
        crate::log_warn!("Tesseract download failed: {message}");
        Err(message)
    };
    match status {
        Err(e) => fail(format!(
            "Không tải được gói Tesseract (lỗi mạng {}). Kiểm tra kết nối Internet, hoặc tải tay {PACKAGE_FILE} \
             ở {PACKAGE_PAGE} rồi đặt cạnh TusTran.exe.",
            e.code
        )),
        Ok(404) => fail(format!(
            "Trang phát hành chưa có gói {PACKAGE_FILE}. Tải tay ở {PACKAGE_PAGE} (nếu có) rồi đặt cạnh TusTran.exe."
        )),
        Ok(status) if status != 200 => fail(format!("Không tải được gói Tesseract: máy chủ trả về mã {status}.")),
        Ok(_) => match write_error {
            Some(e) => fail(format!("Không lưu được gói Tesseract: {e}")),
            None => {
                crate::log_info!("Downloaded the Tesseract add-on: {done} bytes");
                Ok(path)
            }
        },
    }
}

/// tar.exe ships with Windows 10 1803 and later.
fn tar_exe() -> Option<PathBuf> {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    Some(root.join("System32").join("tar.exe")).filter(|p| p.is_file())
}

/// Unzips `package` and moves its `tesseract` folder to `target`, replacing
/// an older copy only once the new one is complete and works.
fn unpack(package: &Path, target: &Path, progress: &dyn Fn(Step)) -> Result<(), String> {
    progress(Step::Unpacking);
    let parent = target.parent().ok_or("Thư mục cài không hợp lệ.")?;
    let manual = || format!("Hãy giải nén tay {} rồi chép thư mục tesseract trong đó vào {}.", package.display(), parent.display());
    let tar = tar_exe().ok_or_else(|| format!("Windows này không có tar.exe để giải nén. {}", manual()))?;
    let staging = parent.join("tesseract.new");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|e| format!("Không tạo được thư mục {}: {e}", staging.display()))?;
    let cleanup = || {
        let _ = std::fs::remove_dir_all(&staging);
    };
    let command =
        format!("{} -xf {} -C {}", tesseract::quote(&tar), tesseract::quote(package), tesseract::quote(&staging));
    let output = run_hidden(&command, Duration::from_secs(180));
    let unpacked = staging.join("tesseract");
    match output {
        Ok(out) if out.exit_code == 0 => {}
        Ok(out) => {
            cleanup();
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            crate::log_warn!("tar exited with {}: {stderr}", out.exit_code);
            return Err(format!("Giải nén gói Tesseract thất bại ({stderr}). {}", manual()));
        }
        Err(e) => {
            cleanup();
            return Err(format!("Không chạy được tar.exe: {e}. {}", manual()));
        }
    }
    if let Err(e) = check_files(&unpacked) {
        cleanup();
        return Err(e);
    }
    progress(Step::Checking);
    if let Err(e) = check_runs(&unpacked) {
        cleanup();
        return Err(e);
    }
    let result = replace(&unpacked, target);
    cleanup();
    result
}

/// The files TusTran needs are in `dir`.
fn check_files(dir: &Path) -> Result<(), String> {
    for file in ["tesseract.exe", r"tessdata\vie.traineddata", r"tessdata\configs\tsv"] {
        if !dir.join(file).is_file() {
            return Err(format!("Gói Tesseract không đúng: thiếu {file}."));
        }
    }
    Ok(())
}

/// tesseract.exe starts (all its DLLs are there) and finds the Vietnamese data.
fn check_runs(dir: &Path) -> Result<(), String> {
    let exe = dir.join("tesseract.exe");
    let command = format!("{} --list-langs --tessdata-dir {}", tesseract::quote(&exe), tesseract::quote(&dir.join("tessdata")));
    match run_hidden(&command, Duration::from_secs(30)) {
        Ok(out) if out.exit_code == 0 && String::from_utf8_lossy(&out.stdout).lines().any(|l| l.trim() == "vie") => Ok(()),
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            crate::log_warn!("tesseract --list-langs exited with 0x{:X}: {stderr}", out.exit_code);
            Err(format!("Tesseract vừa giải nén không chạy được (mã 0x{:X}). Gói có thể bị hỏng, hãy thử cài lại.", out.exit_code))
        }
        Err(e) => Err(format!("Tesseract vừa giải nén không chạy được: {e}")),
    }
}

/// Moves `new` to `target`. An existing `target` is set aside first and
/// deleted only after the move, so a failure leaves the old copy working.
fn replace(new: &Path, target: &Path) -> Result<(), String> {
    let old = target.with_file_name("tesseract.old");
    let _ = std::fs::remove_dir_all(&old);
    let had_old = target.exists();
    if had_old {
        std::fs::rename(target, &old).map_err(|e| {
            format!("Không thay được bản Tesseract cũ ở {} (có thể đang được dùng): {e}", target.display())
        })?;
    }
    if let Err(e) = std::fs::rename(new, target) {
        if had_old {
            let _ = std::fs::rename(&old, target);
        }
        return Err(format!("Không chép được Tesseract vào {}: {e}", target.display()));
    }
    if had_old {
        let _ = std::fs::remove_dir_all(&old);
    }
    crate::log_info!("Tesseract add-on installed in {}", target.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tustran-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A zip laid out like the add-on, with placeholder files, made with tar.exe.
    fn fake_package(dir: &Path, with_vie: bool) -> PathBuf {
        let source = dir.join("src");
        let data = source.join("tesseract").join("tessdata");
        std::fs::create_dir_all(data.join("configs")).unwrap();
        std::fs::write(source.join("tesseract").join("tesseract.exe"), b"placeholder").unwrap();
        std::fs::write(data.join("configs").join("tsv"), b"tessedit_create_tsv 1\n").unwrap();
        if with_vie {
            std::fs::write(data.join("vie.traineddata"), b"placeholder").unwrap();
        }
        let zip = dir.join(PACKAGE_FILE);
        let command = format!(
            "{} -a -cf {} -C {} tesseract",
            tesseract::quote(&tar_exe().unwrap()),
            tesseract::quote(&zip),
            tesseract::quote(&source)
        );
        let out = run_hidden(&command, Duration::from_secs(30)).unwrap();
        assert_eq!(out.exit_code, 0, "{}", String::from_utf8_lossy(&out.stderr));
        zip
    }

    #[test]
    fn package_is_unzipped_and_checked() {
        if tar_exe().is_none() {
            eprintln!("skipped: no tar.exe");
            return;
        }
        let dir = temp_dir("unzip");
        let zip = fake_package(&dir, true);
        let target = dir.join("app").join("tesseract");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        // Everything up to running tesseract.exe: the placeholder is not a program.
        let error = unpack(&zip, &target, &|_| {}).unwrap_err();
        assert!(error.contains("không chạy được"), "{error}");
        assert!(!target.exists());
        assert!(!dir.join("app").join("tesseract.new").exists(), "staging folder left behind");

        let incomplete = temp_dir("incomplete");
        let zip = fake_package(&incomplete, false);
        let error = unpack(&zip, &incomplete.join("tesseract"), &|_| {}).unwrap_err();
        assert!(error.contains("vie.traineddata"), "{error}");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&incomplete);
    }

    #[test]
    fn replace_keeps_the_old_copy_until_the_new_one_is_in_place() {
        let dir = temp_dir("replace");
        let target = dir.join("tesseract");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::write(target.join("old.txt"), b"old").unwrap();
        let new = dir.join("staging");
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(new.join("new.txt"), b"new").unwrap();
        replace(&new, &target).unwrap();
        assert!(target.join("new.txt").is_file());
        assert!(!target.join("old.txt").exists());
        assert!(!dir.join("tesseract.old").exists());

        // A missing source fails and leaves the current copy where it was.
        assert!(replace(&dir.join("missing"), &target).is_err());
        assert!(target.join("new.txt").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
