//! Appels au runtime Objective-C et aux cadres système par `dlsym`, sans dépendance externe.

use core::ffi::{c_char, c_int, c_void};
use std::ffi::{CStr, CString};
use std::ptr;
use std::sync::OnceLock;

pub type Id = *mut c_void;
pub type Sel = *mut c_void;

/// Valeur de `RTLD_DEFAULT` sur macOS : `(void *) -2`.
const RTLD_DEFAULT: *mut c_void = -2isize as *mut c_void;

extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn pthread_main_np() -> c_int;
}

/// Sommes-nous sur le fil principal ?
pub fn on_main_thread() -> bool {
    unsafe { pthread_main_np() != 0 }
}

/// Adresse d'un symbole déjà chargé dans l'application.
pub unsafe fn sym(name: &str) -> *mut c_void {
    let Ok(text) = CString::new(name) else {
        return ptr::null_mut();
    };
    dlsym(RTLD_DEFAULT, text.as_ptr())
}

/// Fonction C d'un cadre système (Carbon, etc.), ou `None` si elle est absente.
pub unsafe fn function<T: Copy>(name: &str) -> Option<T> {
    let pointer = sym(name);
    if pointer.is_null() || std::mem::size_of::<T>() != std::mem::size_of::<*mut c_void>() {
        return None;
    }
    Some(std::mem::transmute_copy(&pointer))
}

type GetClass = unsafe extern "C" fn(*const c_char) -> Id;
type SelRegister = unsafe extern "C" fn(*const c_char) -> Sel;
type GetMethod = unsafe extern "C" fn(Id, Sel) -> *mut c_void;
type SetImp = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
type AddMethod = unsafe extern "C" fn(Id, Sel, *mut c_void, *const c_char) -> i8;
type AllocPair = unsafe extern "C" fn(Id, *const c_char, usize) -> Id;
type RegisterPair = unsafe extern "C" fn(Id);

type Send0 = unsafe extern "C" fn(Id, Sel) -> Id;
type Send1 = unsafe extern "C" fn(Id, Sel, Id) -> Id;
type SendPtr = unsafe extern "C" fn(Id, Sel, *const c_char) -> Id;
type SendPtrRet = unsafe extern "C" fn(Id, Sel) -> *const c_void;
type SendVoid0 = unsafe extern "C" fn(Id, Sel);
type SendVoid1 = unsafe extern "C" fn(Id, Sel, Id);
type SendVoid2 = unsafe extern "C" fn(Id, Sel, Id, Id);
type SendBool0 = unsafe extern "C" fn(Id, Sel) -> i8;
type SendBool1 = unsafe extern "C" fn(Id, Sel, Id) -> i8;
type SendVoidBool = unsafe extern "C" fn(Id, Sel, i8);
type SendLevel = unsafe extern "C" fn(Id, Sel, i64);
type SendScript = unsafe extern "C" fn(Id, Sel, Id, i64, i8) -> Id;
type SendEval = unsafe extern "C" fn(Id, Sel, Id, *mut c_void);
type SendPerMail = unsafe extern "C" fn(Id, Sel, Sel, Id, i8);

pub struct Objc {
    msg_send: *mut c_void,
    get_class: GetClass,
    sel_register: SelRegister,
    get_method: GetMethod,
    set_imp: SetImp,
    add_method: AddMethod,
    alloc_pair: AllocPair,
    register_pair: RegisterPair,
}

// Les pointeurs stockés sont des adresses de fonctions du runtime : sans état.
unsafe impl Send for Objc {}
unsafe impl Sync for Objc {}

static OBJC: OnceLock<Objc> = OnceLock::new();

pub fn objc() -> &'static Objc {
    OBJC.get_or_init(|| unsafe {
        let load = |name: &str| sym(name);
        Objc {
            msg_send: load("objc_msgSend"),
            get_class: std::mem::transmute::<*mut c_void, GetClass>(load("objc_getClass")),
            sel_register: std::mem::transmute::<*mut c_void, SelRegister>(load("sel_registerName")),
            get_method: std::mem::transmute::<*mut c_void, GetMethod>(load(
                "class_getInstanceMethod",
            )),
            set_imp: std::mem::transmute::<*mut c_void, SetImp>(load(
                "method_setImplementation",
            )),
            add_method: std::mem::transmute::<*mut c_void, AddMethod>(load("class_addMethod")),
            alloc_pair: std::mem::transmute::<*mut c_void, AllocPair>(load(
                "objc_allocateClassPair",
            )),
            register_pair: std::mem::transmute::<*mut c_void, RegisterPair>(load(
                "objc_registerClassPair",
            )),
        }
    })
}

impl Objc {
    /// Pointeur brut vers `objc_msgSend` ; `None` si le runtime n'est pas chargé.
    pub fn ready(&self) -> bool {
        !self.msg_send.is_null()
    }

    pub fn sel(&self, name: &str) -> Sel {
        let text = CString::new(name).unwrap_or_default();
        unsafe { (self.sel_register)(text.as_ptr()) }
    }

    pub fn class(&self, name: &str) -> Id {
        let text = CString::new(name).unwrap_or_default();
        unsafe { (self.get_class)(text.as_ptr()) }
    }

    pub unsafe fn id0(&self, obj: Id, name: &str) -> Id {
        let f: Send0 = std::mem::transmute(self.msg_send);
        f(obj, self.sel(name))
    }

    pub unsafe fn id1(&self, obj: Id, name: &str, a: Id) -> Id {
        let f: Send1 = std::mem::transmute(self.msg_send);
        f(obj, self.sel(name), a)
    }

    pub unsafe fn void0(&self, obj: Id, name: &str) {
        let f: SendVoid0 = std::mem::transmute(self.msg_send);
        f(obj, self.sel(name))
    }

    pub unsafe fn void1(&self, obj: Id, name: &str, a: Id) {
        let f: SendVoid1 = std::mem::transmute(self.msg_send);
        f(obj, self.sel(name), a)
    }

    pub unsafe fn void2(&self, obj: Id, name: &str, a: Id, b: Id) {
        let f: SendVoid2 = std::mem::transmute(self.msg_send);
        f(obj, self.sel(name), a, b)
    }

    pub unsafe fn bool0(&self, obj: Id, name: &str) -> bool {
        let f: SendBool0 = std::mem::transmute(self.msg_send);
        f(obj, self.sel(name)) != 0
    }

    pub unsafe fn bool1(&self, obj: Id, name: &str, a: Id) -> bool {
        let f: SendBool1 = std::mem::transmute(self.msg_send);
        f(obj, self.sel(name), a) != 0
    }

    pub unsafe fn set_level(&self, window: Id, level: i64) {
        let f: SendLevel = std::mem::transmute(self.msg_send);
        f(window, self.sel("setLevel:"), level)
    }

    pub unsafe fn activate(&self, app: Id) {
        let f: SendVoidBool = std::mem::transmute(self.msg_send);
        f(app, self.sel("activateIgnoringOtherApps:"), 1)
    }

    /// Chaîne `NSString` (à libérer avec `release`), ou pointeur nul.
    pub unsafe fn string(&self, text: &str) -> Id {
        let clean: String = text
            .chars()
            .map(|c| if c == '\0' { ' ' } else { c })
            .collect();
        let Ok(bytes) = CString::new(clean) else {
            return ptr::null_mut();
        };
        let alloc = self.id0(self.class("NSString"), "alloc");
        if alloc.is_null() {
            return alloc;
        }
        let f: SendPtr = std::mem::transmute(self.msg_send);
        f(alloc, self.sel("initWithUTF8String:"), bytes.as_ptr())
    }

    /// Texte d'une `NSString`, ou `None` pour un autre objet.
    pub unsafe fn text(&self, object: Id) -> Option<String> {
        if object.is_null() {
            return None;
        }
        let is_string = self.bool1(object, "isKindOfClass:", self.class("NSString"));
        if !is_string {
            return None;
        }
        let f: SendPtrRet = std::mem::transmute(self.msg_send);
        let pointer = f(object, self.sel("UTF8String")) as *const c_char;
        if pointer.is_null() {
            return None;
        }
        Some(CStr::from_ptr(pointer).to_string_lossy().into_owned())
    }

    pub unsafe fn release(&self, object: Id) {
        if !object.is_null() {
            self.void0(object, "release");
        }
    }

    /// `[[WKUserScript alloc] initWithSource:injectionTime:forMainFrameOnly:]`.
    pub unsafe fn script(&self, source: Id, main_frame: bool) -> Id {
        let alloc = self.id0(self.class("WKUserScript"), "alloc");
        if alloc.is_null() {
            return alloc;
        }
        let f: SendScript = std::mem::transmute(self.msg_send);
        f(
            alloc,
            self.sel("initWithSource:injectionTime:forMainFrameOnly:"),
            source,
            0,
            main_frame as i8,
        )
    }

    /// `evaluateJavaScript:completionHandler:` ; le gestionnaire de fin est facultatif.
    pub unsafe fn evaluate(&self, view: Id, javascript: Id) {
        let f: SendEval = std::mem::transmute(self.msg_send);
        f(
            view,
            self.sel("evaluateJavaScript:completionHandler:"),
            javascript,
            ptr::null_mut(),
        )
    }

    /// Appelle une méthode sur le fil principal, sans attendre.
    pub unsafe fn perform_on_main(&self, target: Id, selector: &str, argument: Id) {
        let f: SendPerMail = std::mem::transmute(self.msg_send);
        f(
            target,
            self.sel("performSelectorOnMainThread:withObject:waitUntilDone:"),
            self.sel(selector),
            argument,
            0,
        );
    }

    pub unsafe fn method(&self, class: Id, name: &str) -> *mut c_void {
        (self.get_method)(class, self.sel(name))
    }

    pub unsafe fn swap_impl(&self, method: *mut c_void, ours: *mut c_void) -> *mut c_void {
        (self.set_imp)(method, ours)
    }

    pub unsafe fn add_method(
        &self,
        class: Id,
        name: &str,
        implementation: *mut c_void,
        encoding: &str,
    ) -> bool {
        let Ok(text) = CString::new(encoding) else {
            return false;
        };
        (self.add_method)(class, self.sel(name), implementation, text.as_ptr()) != 0
    }

    pub unsafe fn allocate_class(&self, name: &str, superclass: &str) -> Id {
        let text = CString::new(name).unwrap_or_default();
        (self.alloc_pair)(self.class(superclass), text.as_ptr(), 0)
    }

    pub unsafe fn register_class(&self, class: Id) {
        (self.register_pair)(class)
    }
}
