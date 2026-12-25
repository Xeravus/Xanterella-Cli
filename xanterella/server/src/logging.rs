#[macro_export]
macro_rules! log_err {
    (@debug $($msg:expr),* $(,)?) => {
        $crate::log_err!(@format "{:#?}", $($msg),*)
    };
    (@format $fmt:literal, $($msg:expr),*) => {
        |err| {
            $(eprint!("{}: ", $msg);)*
            eprintln!($fmt, err);
            $crate::ApiError::InternalError
        }
    };
    ($($msg:expr),* $(,)?) => {
        $crate::log_err!(@format "{}", $($msg),*)
    };
}
