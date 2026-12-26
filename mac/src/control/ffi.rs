//! Accès aux cadres macOS (CoreFoundation, CoreGraphics, ApplicationServices) par `dlsym`.
//! Aucun lien de compilation vers ces cadres : tout est résolu dans l'application hôte.

use std::ffi::{c_char, c_int, c_long, c_void, CStr, CString};
use std::ptr;
use std::sync::OnceLock;

pub type CFTypeRef = *const c_void;
pub type CFStringRef = *const c_void;
pub type CFArrayRef = *const c_void;
pub type CFDictionaryRef = *const c_void;
pub type CFNumberRef = *const c_void;
pub type CFMutableDataRef = *mut c_void;
pub type CFIndex = c_long;
pub type CGImageRef = *mut c_void;
pub type CGContextRef = *mut c_void;
pub type CGColorSpaceRef = *mut c_void;
pub type Id = *mut c_void;
pub type Sel = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CGPoint {
    pub x: f64,
    pub y: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CGSize {
    pub width: f64,
    pub height: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct CGRect {
    pub origin: CGPoint,
    pub size: CGSize,
}

impl CGRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            origin: CGPoint { x, y },
            size: CGSize { width, height },
        }
    }

    pub fn contains(&self, p: CGPoint) -> bool {
        p.x >= self.origin.x
            && p.y >= self.origin.y
            && p.x < self.origin.x + self.size.width
            && p.y < self.origin.y + self.size.height
    }
}

/// Valeur de `RTLD_DEFAULT` sur macOS : `(void *) -2`.
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;
pub const UTF8: u32 = 0x0800_0100;

extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// Adresse d'un symbole déjà chargé dans l'application.
pub unsafe fn sym(name: &str) -> *mut c_void {
    match CString::new(name) {
        Ok(text) => dlsym(RTLD_DEFAULT, text.as_ptr()),
        Err(_) => ptr::null_mut(),
    }
}

/// Fonction C d'un cadre système, ou `None` si elle est absente.
pub unsafe fn function<T: Copy>(name: &str) -> Option<T> {
    let pointer = sym(name);
    if pointer.is_null() || std::mem::size_of::<T>() != std::mem::size_of::<*mut c_void>() {
        return None;
    }
    Some(std::mem::transmute_copy(&pointer))
}

/// Constante CF exportée sous forme de pointeur (`kCFBooleanTrue`, etc.).
pub unsafe fn constant(name: &str) -> *const c_void {
    let address = sym(name) as *const *const c_void;
    if address.is_null() {
        ptr::null()
    } else {
        *address
    }
}

// --- CoreFoundation ----------------------------------------------------------------------

type ReleaseFn = unsafe extern "C" fn(CFTypeRef);
type StrCreateFn = unsafe extern "C" fn(*const c_void, *const c_char, u32) -> CFStringRef;
type StrPtrFn = unsafe extern "C" fn(CFStringRef, u32) -> *const c_char;
type StrGetFn = unsafe extern "C" fn(CFStringRef, *mut c_char, CFIndex, u32) -> u8;
type StrLenFn = unsafe extern "C" fn(CFStringRef) -> CFIndex;
type StrMaxFn = unsafe extern "C" fn(CFIndex, u32) -> CFIndex;
type TypeIdFn = unsafe extern "C" fn(CFTypeRef) -> usize;
type IdFn = unsafe extern "C" fn() -> usize;
type DictGetFn = unsafe extern "C" fn(CFDictionaryRef, *const c_void) -> *const c_void;
type DictCreateFn = unsafe extern "C" fn(
    *const c_void,
    *const *const c_void,
    *const *const c_void,
    CFIndex,
    *const c_void,
    *const c_void,
) -> CFDictionaryRef;
type NumGetFn = unsafe extern "C" fn(CFNumberRef, c_int, *mut c_void) -> u8;
type NumCreateFn = unsafe extern "C" fn(*const c_void, c_int, *const c_void) -> CFNumberRef;
type ArrCountFn = unsafe extern "C" fn(CFArrayRef) -> CFIndex;
type ArrAtFn = unsafe extern "C" fn(CFArrayRef, CFIndex) -> *const c_void;
type DataCreateFn = unsafe extern "C" fn(*const c_void, CFIndex) -> CFMutableDataRef;
type DataPtrFn = unsafe extern "C" fn(CFMutableDataRef) -> *const u8;
type DataLenFn = unsafe extern "C" fn(CFMutableDataRef) -> CFIndex;
type BoolGetFn = unsafe extern "C" fn(CFTypeRef) -> u8;

const NUMBER_SINT64: c_int = 4;
const NUMBER_FLOAT64: c_int = 13;

pub struct Cf {
    release: ReleaseFn,
    str_create: StrCreateFn,
    str_ptr: StrPtrFn,
    str_get: StrGetFn,
    str_len: StrLenFn,
    str_max: StrMaxFn,
    get_type_id: TypeIdFn,
    string_type_id: IdFn,
    number_type_id: IdFn,
    boolean_type_id: IdFn,
    array_type_id: IdFn,
    dict_type_id: IdFn,
    dict_get: DictGetFn,
    dict_create: DictCreateFn,
    num_get: NumGetFn,
    num_create: NumCreateFn,
    arr_count: ArrCountFn,
    arr_at: ArrAtFn,
    data_create: DataCreateFn,
    data_ptr: DataPtrFn,
    data_len: DataLenFn,
    bool_get: BoolGetFn,
    key_callbacks: *const c_void,
    value_callbacks: *const c_void,
    pub boolean_true: *const c_void,
}

unsafe impl Send for Cf {}
unsafe impl Sync for Cf {}

static CF: OnceLock<Option<Cf>> = OnceLock::new();

pub fn cf() -> Option<&'static Cf> {
    CF.get_or_init(|| unsafe {
        Some(Cf {
            release: function("CFRelease")?,
            str_create: function("CFStringCreateWithCString")?,
            str_ptr: function("CFStringGetCStringPtr")?,
            str_get: function("CFStringGetCString")?,
            str_len: function("CFStringGetLength")?,
            str_max: function("CFStringGetMaximumSizeForEncoding")?,
            get_type_id: function("CFGetTypeID")?,
            string_type_id: function("CFStringGetTypeID")?,
            number_type_id: function("CFNumberGetTypeID")?,
            boolean_type_id: function("CFBooleanGetTypeID")?,
            array_type_id: function("CFArrayGetTypeID")?,
            dict_type_id: function("CFDictionaryGetTypeID")?,
            dict_get: function("CFDictionaryGetValue")?,
            dict_create: function("CFDictionaryCreate")?,
            num_get: function("CFNumberGetValue")?,
            num_create: function("CFNumberCreate")?,
            arr_count: function("CFArrayGetCount")?,
            arr_at: function("CFArrayGetValueAtIndex")?,
            data_create: function("CFDataCreateMutable")?,
            data_ptr: function("CFDataGetBytePtr")?,
            data_len: function("CFDataGetLength")?,
            bool_get: function("CFBooleanGetValue")?,
            key_callbacks: sym("kCFTypeDictionaryKeyCallBacks"),
            value_callbacks: sym("kCFTypeDictionaryValueCallBacks"),
            boolean_true: constant("kCFBooleanTrue"),
        })
    })
    .as_ref()
}

impl Cf {
    pub unsafe fn release(&self, object: CFTypeRef) {
        if !object.is_null() {
            (self.release)(object);
        }
    }

    /// Chaîne CF (à libérer avec `release`), ou pointeur nul.
    pub unsafe fn string(&self, text: &str) -> CFStringRef {
        let Ok(clean) = CString::new(text) else {
            return ptr::null();
        };
        (self.str_create)(ptr::null(), clean.as_ptr(), UTF8)
    }

    pub unsafe fn kind(&self, object: CFTypeRef) -> usize {
        if object.is_null() {
            0
        } else {
            (self.get_type_id)(object)
        }
    }

    pub unsafe fn is_string(&self, object: CFTypeRef) -> bool {
        !object.is_null() && self.kind(object) == (self.string_type_id)()
    }

    pub unsafe fn is_number(&self, object: CFTypeRef) -> bool {
        !object.is_null() && self.kind(object) == (self.number_type_id)()
    }

    pub unsafe fn is_boolean(&self, object: CFTypeRef) -> bool {
        !object.is_null() && self.kind(object) == (self.boolean_type_id)()
    }

    pub unsafe fn is_array(&self, object: CFTypeRef) -> bool {
        !object.is_null() && self.kind(object) == (self.array_type_id)()
    }

    pub unsafe fn is_dict(&self, object: CFTypeRef) -> bool {
        !object.is_null() && self.kind(object) == (self.dict_type_id)()
    }

    /// Texte d'une chaîne CF, ou `None` pour un autre objet.
    pub unsafe fn text(&self, object: CFTypeRef) -> Option<String> {
        if !self.is_string(object) {
            return None;
        }
        let fast = (self.str_ptr)(object, UTF8);
        if !fast.is_null() {
            return Some(CStr::from_ptr(fast).to_string_lossy().into_owned());
        }
        let length = (self.str_len)(object);
        let size = (self.str_max)(length, UTF8).max(0) + 1;
        let mut buffer = vec![0i8; size as usize];
        if (self.str_get)(object, buffer.as_mut_ptr() as *mut c_char, size, UTF8) != 0 {
            Some(
                CStr::from_ptr(buffer.as_ptr() as *const c_char)
                    .to_string_lossy()
                    .into_owned(),
            )
        } else {
            None
        }
    }

    pub unsafe fn get(&self, dict: CFDictionaryRef, key: &str) -> *const c_void {
        if !self.is_dict(dict) {
            return ptr::null();
        }
        let name = self.string(key);
        if name.is_null() {
            return ptr::null();
        }
        let value = (self.dict_get)(dict, name);
        self.release(name);
        value
    }

    pub unsafe fn dict_text(&self, dict: CFDictionaryRef, key: &str) -> Option<String> {
        self.text(self.get(dict, key))
    }

    pub unsafe fn dict_i64(&self, dict: CFDictionaryRef, key: &str) -> Option<i64> {
        self.number_i64(self.get(dict, key))
    }

    pub unsafe fn dict_f64(&self, dict: CFDictionaryRef, key: &str) -> Option<f64> {
        self.number_f64(self.get(dict, key))
    }

    pub unsafe fn number_i64(&self, number: CFTypeRef) -> Option<i64> {
        if !self.is_number(number) {
            return None;
        }
        let mut out = 0i64;
        let ok = (self.num_get)(number, NUMBER_SINT64, &mut out as *mut _ as *mut c_void);
        (ok != 0).then_some(out)
    }

    pub unsafe fn number_f64(&self, number: CFTypeRef) -> Option<f64> {
        if !self.is_number(number) {
            return None;
        }
        let mut out = 0f64;
        let ok = (self.num_get)(number, NUMBER_FLOAT64, &mut out as *mut _ as *mut c_void);
        (ok != 0).then_some(out)
    }

    #[allow(dead_code)]
    pub unsafe fn number_create_f64(&self, value: f64) -> CFNumberRef {
        let mut v = value;
        (self.num_create)(ptr::null(), NUMBER_FLOAT64, &mut v as *mut _ as *const c_void)
    }

    pub unsafe fn bool_value(&self, object: CFTypeRef) -> Option<bool> {
        self.is_boolean(object)
            .then(|| (self.bool_get)(object) != 0)
    }

    pub unsafe fn array_count(&self, array: CFArrayRef) -> usize {
        if !self.is_array(array) {
            return 0;
        }
        (self.arr_count)(array).max(0) as usize
    }

    pub unsafe fn array_get(&self, array: CFArrayRef, index: usize) -> *const c_void {
        (self.arr_at)(array, index as CFIndex)
    }

    /// Dictionnaire CF à partir de clés et valeurs (toutes retenues).
    pub unsafe fn dictionary(&self, keys: &[CFTypeRef], values: &[CFTypeRef]) -> CFDictionaryRef {
        let count = keys.len().min(values.len()) as CFIndex;
        (self.dict_create)(
            ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            count,
            self.key_callbacks,
            self.value_callbacks,
        )
    }

    pub unsafe fn data_create(&self) -> CFMutableDataRef {
        (self.data_create)(ptr::null(), 0)
    }

    pub unsafe fn data_bytes(&self, data: CFMutableDataRef) -> Vec<u8> {
        if data.is_null() {
            return Vec::new();
        }
        let pointer = (self.data_ptr)(data);
        let length = (self.data_len)(data).max(0) as usize;
        if pointer.is_null() || length == 0 {
            return Vec::new();
        }
        std::slice::from_raw_parts(pointer, length).to_vec()
    }
}

// --- Objective-C (pour NSWorkspace / NSRunningApplication) ---------------------------------

type MsgSend = unsafe extern "C" fn(Id, Sel) -> i64;

/// Appelle une méthode Objective-C qui renvoie un entier (`NSInteger`, `int`).
pub unsafe fn msg_i64(object: Id, name: &str) -> i64 {
    static SEND: OnceLock<usize> = OnceLock::new();
    let send = *SEND.get_or_init(|| sym("objc_msgSend") as usize);
    if send == 0 || object.is_null() {
        return 0;
    }
    let selector = crate::objc::objc().sel(name);
    let function: MsgSend = std::mem::transmute(send);
    function(object, selector)
}

/// Chaîne d'un objet Objective-C, ou `None`.
pub unsafe fn objc_text(object: Id) -> Option<String> {
    crate::objc::objc().text(object)
}
