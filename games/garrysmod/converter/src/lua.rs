//! The few functions of the game's Lua that the module needs, found in the running game.

use std::ffi::{CStr, c_char, c_int, c_void};
use std::mem::transmute;

pub type State = *mut c_void;
pub type Function = unsafe extern "C-unwind" fn(State) -> c_int;

const GLOBALS: c_int = -10002;
const FROM_ADDRESS: u32 = 4;
const PIN: u32 = 1;

unsafe extern "system" {
    fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
    fn GetModuleHandleExA(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
    fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
}

macro_rules! lua {
    ($($name:ident($($argument:ident: $type:ty),*) $(-> $result:ty)?;)*) => { $(
        unsafe fn $name(state: State, $($argument: $type),*) $(-> $result)? {
            unsafe {
                let module = GetModuleHandleA(c"lua_shared.dll".as_ptr());
                let function = GetProcAddress(module, concat!(stringify!($name), "\0").as_ptr().cast());
                let function: unsafe extern "C-unwind" fn(State, $($type),*) $(-> $result)? = transmute(function);
                function(state, $($argument),*)
            }
        }
    )* };
}

lua! {
    lua_createtable(items: c_int, fields: c_int);
    lua_pushcclosure(function: Function, values: c_int);
    lua_pushlstring(text: *const c_char, length: usize);
    lua_setfield(table: c_int, name: *const c_char);
    lua_tolstring(argument: c_int, length: *mut usize) -> *const c_char;
}

/// Makes `functions` available to Lua as the global table `name`.
pub unsafe fn publish(state: State, name: &CStr, functions: &[(&CStr, Function)]) {
    unsafe {
        lua_createtable(state, 0, functions.len() as c_int);
        for (name, function) in functions {
            lua_pushcclosure(state, *function, 0);
            lua_setfield(state, -2, name.as_ptr());
        }
        lua_setfield(state, GLOBALS, name.as_ptr());
    }
}

/// An argument as text. Anything else counts as empty.
pub unsafe fn argument(state: State, number: c_int) -> String {
    let mut length = 0;
    let text = unsafe { lua_tolstring(state, number, &mut length) };
    if text.is_null() {
        return String::new();
    }
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(text.cast(), length) }).into_owned()
}

/// Ends a function with one text as its result.
pub unsafe fn answer(state: State, text: &str) -> c_int {
    unsafe { lua_pushlstring(state, text.as_ptr().cast(), text.len()) };
    1
}

/// Keeps the module in memory after Lua lets go of it, because its threads may still be running.
pub fn pin() {
    let mut module = std::ptr::null_mut();
    unsafe { GetModuleHandleExA(FROM_ADDRESS | PIN, pin as *const c_void, &mut module) };
}
