//! Windows OCR (Windows.Media.Ocr) through raw WinRT calls, without the
//! `windows` crate: a few interface pointers and their vtable slots.
//!
//! Interface ids and method order come from the Windows SDK metadata
//! (Windows.Media.winmd, Windows.Foundation.winmd...). A WinRT interface
//! vtable starts with the 6 IInspectable methods, so a method's slot is 6 +
//! its position in the interface.
#![allow(non_snake_case, clippy::upper_case_acronyms)]

use std::ffi::c_void;
use std::ptr::{null_mut, NonNull};
use std::time::{Duration, Instant};

use super::{Image, Line, Word};
use crate::win32::{GUID, HRESULT};

type HSTRING = *mut c_void;
type Raw = *mut c_void;

windows_targets::link!("api-ms-win-core-winrt-l1-1-0.dll" "system" fn RoInitialize(inittype: i32) -> HRESULT);
windows_targets::link!("api-ms-win-core-winrt-l1-1-0.dll" "system" fn RoUninitialize());
windows_targets::link!("api-ms-win-core-winrt-l1-1-0.dll" "system" fn RoGetActivationFactory(activatableclassid: HSTRING, iid: *const GUID, factory: *mut Raw) -> HRESULT);
windows_targets::link!("api-ms-win-core-winrt-string-l1-1-0.dll" "system" fn WindowsCreateString(sourcestring: *const u16, length: u32, string: *mut HSTRING) -> HRESULT);
windows_targets::link!("api-ms-win-core-winrt-string-l1-1-0.dll" "system" fn WindowsDeleteString(string: HSTRING) -> HRESULT);
windows_targets::link!("api-ms-win-core-winrt-string-l1-1-0.dll" "system" fn WindowsGetStringRawBuffer(string: HSTRING, length: *mut u32) -> *const u16);

const RO_INIT_MULTITHREADED: i32 = 1;
const E_FAIL: HRESULT = 0x8000_4005u32 as i32;
const E_POINTER: HRESULT = 0x8000_4003u32 as i32;
/// HRESULT_FROM_WIN32(ERROR_TIMEOUT)
const E_TIMEOUT: HRESULT = 0x8007_05B4u32 as i32;

const fn guid(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> GUID {
    GUID { data1, data2, data3, data4 }
}

const IID_IOCR_ENGINE_STATICS: GUID = guid(0x5BFF_A85A, 0x3384, 0x3540, [0x99, 0x40, 0x69, 0x91, 0x20, 0xD4, 0x28, 0xA8]);
const IID_ILANGUAGE_FACTORY: GUID = guid(0x9B02_52AC, 0x0C27, 0x44F8, [0xB7, 0x92, 0x97, 0x93, 0xFB, 0x66, 0xC6, 0x3E]);
const IID_ISOFTWARE_BITMAP_STATICS: GUID = guid(0xDF03_85DB, 0x672F, 0x4A9D, [0x80, 0x6E, 0xC2, 0x44, 0x2F, 0x34, 0x3E, 0x86]);
const IID_ICRYPTOGRAPHIC_BUFFER_STATICS: GUID =
    guid(0x320B_7E22, 0x3CB0, 0x4CDF, [0x86, 0x63, 0x1D, 0x28, 0x91, 0x00, 0x65, 0xEB]);
const IID_IASYNC_INFO: GUID = guid(0x0000_0036, 0x0000, 0x0000, [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46]);

// Vtable slots. IUnknown: 0 QueryInterface, 2 Release.
const QUERY_INTERFACE: usize = 0;
const RELEASE: usize = 2;
// IOcrEngineStatics
const STATICS_MAX_IMAGE_DIMENSION: usize = 6;
const STATICS_AVAILABLE_LANGUAGES: usize = 7;
const STATICS_TRY_CREATE_FROM_LANGUAGE: usize = 9;
const STATICS_TRY_CREATE_FROM_USER_PROFILE: usize = 10;
// IOcrEngine
const ENGINE_RECOGNIZE_ASYNC: usize = 6;
const ENGINE_RECOGNIZER_LANGUAGE: usize = 7;
// IOcrResult
const RESULT_LINES: usize = 6;
// IOcrLine
const LINE_WORDS: usize = 6;
// IOcrWord
const WORD_BOUNDING_RECT: usize = 6;
const WORD_TEXT: usize = 7;
// ILanguageFactory / ILanguage
const LANGUAGE_FACTORY_CREATE: usize = 6;
const LANGUAGE_TAG: usize = 6;
// ISoftwareBitmapStatics
const BITMAP_CREATE_COPY_FROM_BUFFER: usize = 9;
// ICryptographicBufferStatics
const CRYPTO_CREATE_FROM_BYTE_ARRAY: usize = 9;
// IAsyncInfo
const ASYNC_STATUS: usize = 7;
const ASYNC_ERROR_CODE: usize = 8;
const ASYNC_CANCEL: usize = 9;
// IAsyncOperation<T>
const ASYNC_GET_RESULTS: usize = 8;
// IVectorView<T>
const VECTOR_GET_AT: usize = 6;
const VECTOR_SIZE: usize = 7;

/// Windows.Graphics.Imaging.BitmapPixelFormat.Bgra8
const PIXEL_FORMAT_BGRA8: i32 = 87;
/// Windows.Foundation.AsyncStatus
const STATUS_STARTED: i32 = 0;
const STATUS_COMPLETED: i32 = 1;
const STATUS_CANCELED: i32 = 2;

const RECOGNIZE_TIMEOUT: Duration = Duration::from_secs(15);

pub type Result<T> = std::result::Result<T, HRESULT>;

/// Windows.Foundation.Rect
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RectF {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

fn check(hr: HRESULT) -> Result<()> {
    if hr < 0 {
        Err(hr)
    } else {
        Ok(())
    }
}

/// A WinRT string, deleted when dropped.
struct HString(HSTRING);

impl HString {
    fn new(s: &str) -> Result<HString> {
        let w: Vec<u16> = s.encode_utf16().collect();
        let mut h: HSTRING = null_mut();
        check(unsafe { WindowsCreateString(w.as_ptr(), w.len() as u32, &mut h) })?;
        Ok(HString(h))
    }

    /// Takes ownership of `h` (may be null: the empty string).
    fn to_string_and_free(h: HSTRING) -> String {
        let s = HString(h);
        let mut len = 0u32;
        let ptr = unsafe { WindowsGetStringRawBuffer(s.0, &mut len) };
        if ptr.is_null() || len == 0 {
            return String::new();
        }
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(ptr, len as usize) })
    }
}

impl Drop for HString {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                WindowsDeleteString(self.0);
            }
        }
    }
}

/// An owned COM/WinRT interface pointer, released when dropped.
struct Com(NonNull<c_void>);

impl Com {
    /// Takes ownership of `raw` (one reference); None if null.
    fn from_raw(raw: Raw) -> Option<Com> {
        NonNull::new(raw).map(Com)
    }

    fn raw(&self) -> Raw {
        self.0.as_ptr()
    }

    /// Function pointer in vtable slot `index`, as type `F`.
    unsafe fn slot<F: Copy>(&self, index: usize) -> F {
        let vtable = *(self.raw() as *const *const usize);
        let entry = *vtable.add(index);
        std::mem::transmute_copy(&entry)
    }

    fn query(&self, iid: &GUID) -> Result<Com> {
        let mut out: Raw = null_mut();
        let f: unsafe extern "system" fn(Raw, *const GUID, *mut Raw) -> HRESULT = unsafe { self.slot(QUERY_INTERFACE) };
        check(unsafe { f(self.raw(), iid, &mut out) })?;
        Com::from_raw(out).ok_or(E_POINTER)
    }

    /// Calls a method with no input and one interface output; Ok(None) if null.
    fn get_object(&self, slot: usize) -> Result<Option<Com>> {
        let mut out: Raw = null_mut();
        let f: unsafe extern "system" fn(Raw, *mut Raw) -> HRESULT = unsafe { self.slot(slot) };
        check(unsafe { f(self.raw(), &mut out) })?;
        Ok(Com::from_raw(out))
    }

    fn get_required(&self, slot: usize) -> Result<Com> {
        self.get_object(slot)?.ok_or(E_POINTER)
    }

    /// Calls a method taking one interface and returning one; Ok(None) if null.
    fn call_object(&self, slot: usize, arg: &Com) -> Result<Option<Com>> {
        let mut out: Raw = null_mut();
        let f: unsafe extern "system" fn(Raw, Raw, *mut Raw) -> HRESULT = unsafe { self.slot(slot) };
        check(unsafe { f(self.raw(), arg.raw(), &mut out) })?;
        Ok(Com::from_raw(out))
    }

    fn get_u32(&self, slot: usize) -> Result<u32> {
        let mut out = 0u32;
        let f: unsafe extern "system" fn(Raw, *mut u32) -> HRESULT = unsafe { self.slot(slot) };
        check(unsafe { f(self.raw(), &mut out) })?;
        Ok(out)
    }

    fn get_i32(&self, slot: usize) -> Result<i32> {
        let mut out = 0i32;
        let f: unsafe extern "system" fn(Raw, *mut i32) -> HRESULT = unsafe { self.slot(slot) };
        check(unsafe { f(self.raw(), &mut out) })?;
        Ok(out)
    }

    fn get_string(&self, slot: usize) -> Result<String> {
        let mut out: HSTRING = null_mut();
        let f: unsafe extern "system" fn(Raw, *mut HSTRING) -> HRESULT = unsafe { self.slot(slot) };
        check(unsafe { f(self.raw(), &mut out) })?;
        Ok(HString::to_string_and_free(out))
    }

    /// IVectorView<T>: the items, as their default interfaces.
    fn vector_items(&self) -> Result<Vec<Com>> {
        let size = self.get_u32(VECTOR_SIZE)?;
        let get_at: unsafe extern "system" fn(Raw, u32, *mut Raw) -> HRESULT = unsafe { self.slot(VECTOR_GET_AT) };
        let mut items = Vec::with_capacity(size as usize);
        for i in 0..size {
            let mut out: Raw = null_mut();
            check(unsafe { get_at(self.raw(), i, &mut out) })?;
            items.extend(Com::from_raw(out));
        }
        Ok(items)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        unsafe {
            let release: unsafe extern "system" fn(Raw) -> u32 = self.slot(RELEASE);
            release(self.raw());
        }
    }
}

// Interface pointers are free-threaded (agile) in the multithreaded apartment.
unsafe impl Send for Com {}

fn factory(class: &str, iid: &GUID) -> Result<Com> {
    let name = HString::new(class)?;
    let mut out: Raw = null_mut();
    check(unsafe { RoGetActivationFactory(name.0, iid, &mut out) })?;
    Com::from_raw(out).ok_or(E_POINTER)
}

/// Joins the multithreaded apartment for the life of the value.
pub struct Apartment(bool);

impl Apartment {
    pub fn enter() -> Apartment {
        // S_FALSE (already initialized) also needs a matching RoUninitialize.
        Apartment(unsafe { RoInitialize(RO_INIT_MULTITHREADED) } >= 0)
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.0 {
            unsafe { RoUninitialize() };
        }
    }
}

fn language(tag: &str) -> Result<Com> {
    let languages = factory("Windows.Globalization.Language", &IID_ILANGUAGE_FACTORY)?;
    let tag = HString::new(tag)?;
    let mut out: Raw = null_mut();
    let create: unsafe extern "system" fn(Raw, HSTRING, *mut Raw) -> HRESULT =
        unsafe { languages.slot(LANGUAGE_FACTORY_CREATE) };
    check(unsafe { create(languages.raw(), tag.0, &mut out) })?;
    Com::from_raw(out).ok_or(E_POINTER)
}

/// Waits for an IAsyncOperation<T> and returns its result.
fn wait_for(operation: &Com, timeout: Duration) -> Result<Com> {
    let info = operation.query(&IID_IASYNC_INFO)?;
    let deadline = Instant::now() + timeout;
    let status = loop {
        let status = info.get_i32(ASYNC_STATUS)?;
        if status != STATUS_STARTED {
            break status;
        }
        if Instant::now() > deadline {
            let cancel: unsafe extern "system" fn(Raw) -> HRESULT = unsafe { info.slot(ASYNC_CANCEL) };
            unsafe { cancel(info.raw()) };
            return Err(E_TIMEOUT);
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    match status {
        STATUS_COMPLETED => operation.get_required(ASYNC_GET_RESULTS),
        STATUS_CANCELED => Err(E_FAIL),
        _ => {
            let code = info.get_i32(ASYNC_ERROR_CODE).unwrap_or(E_FAIL);
            Err(if code < 0 { code } else { E_FAIL })
        }
    }
}

/// A SoftwareBitmap (Bgra8) holding a copy of `image`.
fn software_bitmap(image: &Image) -> Result<Com> {
    let crypto = factory("Windows.Security.Cryptography.CryptographicBuffer", &IID_ICRYPTOGRAPHIC_BUFFER_STATICS)?;
    let mut buffer: Raw = null_mut();
    let from_bytes: unsafe extern "system" fn(Raw, u32, *const u8, *mut Raw) -> HRESULT =
        unsafe { crypto.slot(CRYPTO_CREATE_FROM_BYTE_ARRAY) };
    check(unsafe { from_bytes(crypto.raw(), image.bgra.len() as u32, image.bgra.as_ptr(), &mut buffer) })?;
    let buffer = Com::from_raw(buffer).ok_or(E_POINTER)?;

    let bitmaps = factory("Windows.Graphics.Imaging.SoftwareBitmap", &IID_ISOFTWARE_BITMAP_STATICS)?;
    let mut bitmap: Raw = null_mut();
    let copy_from: unsafe extern "system" fn(Raw, Raw, i32, i32, i32, *mut Raw) -> HRESULT =
        unsafe { bitmaps.slot(BITMAP_CREATE_COPY_FROM_BUFFER) };
    check(unsafe {
        copy_from(
            bitmaps.raw(),
            buffer.raw(),
            PIXEL_FORMAT_BGRA8,
            image.width as i32,
            image.height as i32,
            &mut bitmap,
        )
    })?;
    Com::from_raw(bitmap).ok_or(E_POINTER)
}

/// Windows.Media.Ocr.OcrEngine statics. Use on a thread inside an [`Apartment`].
pub struct WindowsOcr {
    statics: Com,
}

/// One recognizer, for one language.
pub struct Recognizer {
    engine: Com,
    /// BCP-47 tag of the recognizer language, e.g. "en-US" or "ja".
    pub tag: String,
}

impl WindowsOcr {
    pub fn new() -> Result<WindowsOcr> {
        Ok(WindowsOcr { statics: factory("Windows.Media.Ocr.OcrEngine", &IID_IOCR_ENGINE_STATICS)? })
    }

    /// Largest width or height RecognizeAsync accepts.
    pub fn max_image_dimension(&self) -> u32 {
        self.statics.get_u32(STATICS_MAX_IMAGE_DIMENSION).unwrap_or(2600).max(100)
    }

    /// Tags of the installed OCR languages, e.g. ["en-US", "ja"].
    pub fn languages(&self) -> Result<Vec<String>> {
        let list = self.statics.get_required(STATICS_AVAILABLE_LANGUAGES)?;
        Ok(list.vector_items()?.iter().filter_map(|l| l.get_string(LANGUAGE_TAG).ok()).collect())
    }

    /// Recognizer for `tag` (e.g. "ja"); None if that language is not installed.
    pub fn recognizer(&self, tag: &str) -> Option<Recognizer> {
        let lang = language(tag).ok()?;
        let engine = self.statics.call_object(STATICS_TRY_CREATE_FROM_LANGUAGE, &lang).ok()??;
        Some(Recognizer::new(engine))
    }

    /// Recognizer for the first user language that has OCR installed.
    pub fn user_profile_recognizer(&self) -> Option<Recognizer> {
        let engine = self.statics.get_object(STATICS_TRY_CREATE_FROM_USER_PROFILE).ok()??;
        Some(Recognizer::new(engine))
    }
}

impl Recognizer {
    fn new(engine: Com) -> Recognizer {
        let tag = engine
            .get_object(ENGINE_RECOGNIZER_LANGUAGE)
            .ok()
            .flatten()
            .and_then(|l| l.get_string(LANGUAGE_TAG).ok())
            .unwrap_or_default();
        Recognizer { engine, tag }
    }

    /// Lines of text found in `image` (at most max_image_dimension per side).
    pub fn recognize(&self, image: &Image) -> Result<Vec<Line>> {
        let bitmap = software_bitmap(image)?;
        let operation = self.engine.call_object(ENGINE_RECOGNIZE_ASYNC, &bitmap)?.ok_or(E_POINTER)?;
        let result = wait_for(&operation, RECOGNIZE_TIMEOUT)?;
        let mut lines = Vec::new();
        for line in result.get_required(RESULT_LINES)?.vector_items()? {
            let mut words = Vec::new();
            for word in line.get_required(LINE_WORDS)?.vector_items()? {
                let mut r = RectF::default();
                let rect: unsafe extern "system" fn(Raw, *mut RectF) -> HRESULT = unsafe { word.slot(WORD_BOUNDING_RECT) };
                check(unsafe { rect(word.raw(), &mut r) })?;
                words.push(Word {
                    text: word.get_string(WORD_TEXT)?,
                    left: r.x,
                    top: r.y,
                    right: r.x + r.width,
                    bottom: r.y + r.height,
                });
            }
            if !words.is_empty() {
                lines.push(Line { words });
            }
        }
        Ok(lines)
    }
}
