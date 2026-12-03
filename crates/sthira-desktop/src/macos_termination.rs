//! Bridge AppKit termination (including Dock Quit) to the guarded Tauri Quit path.
use std::ffi::{c_char, c_void};
use std::sync::OnceLock;

type Object = *mut c_void;
type Selector = *const c_void;
type Termination = extern "C-unwind" fn(Object, Selector, Object) -> usize;
static QUIT: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> Object;
    fn object_getClass(object: Object) -> Object;
    fn sel_registerName(name: *const c_char) -> Selector;
    fn class_getInstanceMethod(class: Object, selector: Selector) -> Object;
    fn class_addMethod(
        class: Object,
        selector: Selector,
        implementation: *const c_void,
        types: *const c_char,
    ) -> i8;
    fn objc_msgSend();
}

extern "C-unwind" fn should_terminate(_: Object, _: Selector, _: Object) -> usize {
    if let Some(quit) = QUIT.get() {
        quit();
    }
    // NSTerminateCancel: the numbered renderer handshake decides whether to exit.
    0
}

// Called on the main thread during Tauri setup, after AppKit created its delegate.
pub fn install<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> Result<(), String> {
    let app = app.clone();
    QUIT.set(Box::new(move || app.exit(0)))
        .map_err(|_| "The macOS quit guard is already installed.")?;
    unsafe {
        let class = objc_getClass(c"NSApplication".as_ptr());
        if class.is_null() {
            return Err("AppKit is unavailable for the quit guard.".into());
        }
        // Both selectors return unretained Objective-C object pointers and take no arguments.
        let send: unsafe extern "C-unwind" fn(Object, Selector) -> Object =
            std::mem::transmute(objc_msgSend as *const ());
        let application = send(class, sel_registerName(c"sharedApplication".as_ptr()));
        let delegate = send(application, sel_registerName(c"delegate".as_ptr()));
        if delegate.is_null() {
            return Err("The macOS application delegate is unavailable.".into());
        }
        add_termination_method(object_getClass(delegate), should_terminate)
    }
}

// Add only the missing delegate method. Never replace a framework implementation.
unsafe fn add_termination_method(class: Object, callback: Termination) -> Result<(), String> {
    let selector = sel_registerName(c"applicationShouldTerminate:".as_ptr());
    if !class_getInstanceMethod(class, selector).is_null() {
        return Err("The macOS application already has a termination handler; quit integration needs review.".into());
    }
    // NSUInteger is 64-bit on both supported Mac architectures; arguments are self, _cmd, NSApp.
    if class_addMethod(class, selector, callback as *const c_void, c"Q@:@".as_ptr()) == 0 {
        return Err("Could not install the macOS save-before-quit guard.".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use sthira_desktop::close_requests::{CloseAction, CloseRequests};

    unsafe extern "C" {
        fn objc_allocateClassPair(superclass: Object, name: *const c_char, extra: usize) -> Object;
        fn objc_registerClassPair(class: Object);
    }

    unsafe fn new_class(name: &std::ffi::CStr) -> Object {
        let superclass = objc_getClass(c"NSObject".as_ptr());
        let class = objc_allocateClassPair(superclass, name.as_ptr(), 0);
        assert!(!class.is_null());
        objc_registerClassPair(class);
        class
    }

    #[test]
    fn appkit_quit_is_cancelled_until_the_numbered_save_request_is_confirmed() {
        let requests = Arc::new(CloseRequests::default());
        let pending = requests.clone();
        assert!(QUIT
            .set(Box::new(move || {
                pending.request(CloseAction::Quit);
            }))
            .is_ok());
        unsafe {
            let class = new_class(c"SthiraTerminationRoutingTest");
            add_termination_method(class, should_terminate).unwrap();
            let selector = sel_registerName(c"applicationShouldTerminate:".as_ptr());
            assert!(
                !class_getInstanceMethod(class, selector).is_null(),
                "Dock Quit must reach Sthira's save guard"
            );
            let send: unsafe extern "C-unwind" fn(Object, Selector) -> Object =
                std::mem::transmute(objc_msgSend as *const ());
            let delegate = send(class, sel_registerName(c"new".as_ptr()));
            let terminate: unsafe extern "C-unwind" fn(Object, Selector, Object) -> usize =
                std::mem::transmute(objc_msgSend as *const ());
            assert_eq!(terminate(delegate, selector, std::ptr::null_mut()), 0);
            assert!(requests.confirm(None).is_err());
            assert_eq!(requests.confirm(Some(1)).unwrap(), CloseAction::Quit);
            let release: unsafe extern "C-unwind" fn(Object, Selector) =
                std::mem::transmute(objc_msgSend as *const ());
            release(delegate, sel_registerName(c"release".as_ptr()));
        }
    }

    #[test]
    fn an_existing_framework_termination_handler_is_never_overwritten() {
        extern "C-unwind" fn existing(_: Object, _: Selector, _: Object) -> usize {
            1
        }
        unsafe {
            let class = new_class(c"SthiraTerminationConflictTest");
            let selector = sel_registerName(c"applicationShouldTerminate:".as_ptr());
            assert_ne!(
                class_addMethod(class, selector, existing as *const c_void, c"Q@:@".as_ptr()),
                0
            );
            assert!(add_termination_method(class, should_terminate).is_err());
            let send: unsafe extern "C-unwind" fn(Object, Selector) -> Object =
                std::mem::transmute(objc_msgSend as *const ());
            let delegate = send(class, sel_registerName(c"new".as_ptr()));
            let terminate: unsafe extern "C-unwind" fn(Object, Selector, Object) -> usize =
                std::mem::transmute(objc_msgSend as *const ());
            assert_eq!(terminate(delegate, selector, std::ptr::null_mut()), 1);
            let release: unsafe extern "C-unwind" fn(Object, Selector) =
                std::mem::transmute(objc_msgSend as *const ());
            release(delegate, sel_registerName(c"release".as_ptr()));
        }
    }
}
