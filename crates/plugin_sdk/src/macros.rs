/// Exports the `.adp` wasm ABI for a `SourcePlugin` implementation.
///
/// The type must implement `Default + plugin_sdk::SourcePlugin`:
///
/// ```ignore
/// use plugin_sdk::prelude::*;
///
/// #[derive(Default)]
/// struct MySource;
///
/// impl SourcePlugin for MySource { /* ... */ }
///
/// plugin_sdk::register_plugin!(MySource);
/// ```
#[macro_export]
macro_rules! register_plugin {
    ($plugin:ty) => {
        static __ADP_PLUGIN: ::std::sync::OnceLock<$plugin> = ::std::sync::OnceLock::new();

        fn __adp_plugin() -> &'static $plugin {
            __ADP_PLUGIN.get_or_init(<$plugin as ::core::default::Default>::default)
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn adp_abi_version() -> i32 {
            $crate::abi::ABI_VERSION as i32
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn adp_alloc(len: i32) -> i32 {
            $crate::abi::adp_alloc(len)
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn adp_free(ptr: i32, capacity: i32) {
            unsafe { $crate::abi::adp_free(ptr, capacity) }
        }

        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn adp_free_result(ptr: i32) {
            unsafe { $crate::abi::adp_free_result(ptr) }
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn adp_call(ptr: i32, len: i32) -> i32 {
            let request = match unsafe { $crate::abi::decode_request(ptr, len) } {
                Ok(request) => request,
                Err(error) => {
                    let response = $crate::plugin_api::CallResponse::err(&error);
                    return $crate::abi::encode_result(&response);
                }
            };
            let response = $crate::abi::dispatch(__adp_plugin(), request);
            $crate::abi::encode_result(&response)
        }
    };
}

/// Alias for [`register_plugin!`] familiar to Komorei source authors.
#[macro_export]
macro_rules! register_source {
    ($plugin:ty) => {
        $crate::register_plugin!($plugin);
    };
}

/// Logs at INFO level, mirroring `println!` syntax.
#[macro_export]
macro_rules! log_info {
    ($($arg:tt)*) => {
        $crate::host::info(format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_debug {
    ($($arg:tt)*) => {
        $crate::host::debug(format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::host::warn(format!($($arg)*))
    };
}

#[macro_export]
macro_rules! log_error {
    ($($arg:tt)*) => {
        $crate::host::error(format!($($arg)*))
    };
}

/// Prints to the app's Logs tab through the guest logging import.
#[macro_export]
macro_rules! println {
    () => {
        $crate::host::info("")
    };
    ($($arg:tt)*) => {
        $crate::host::info(format!($($arg)*))
    };
}
