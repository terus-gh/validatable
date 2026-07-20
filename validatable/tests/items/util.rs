#[macro_export]
macro_rules! s {
    ($v: expr) => {
        $v.to_owned()
    };
}
pub use s;

#[macro_export]
macro_rules! ns {
    ($v: expr) => {
        NonEmptyString::new(s!($v)).unwrap()
    };
}
pub use ns;

#[macro_export]
macro_rules! e {
    ($v: expr) => {
        Edit::from_input($v)
    };
    ($v: expr, $m: expr) => {
        Edit::with_message($v, $m)
    };
}
pub use e;

#[macro_export]
macro_rules! es {
    ($v: expr) => {
        e!(s!($v))
    };
    ($v: expr, $m: expr) => {
        e!(s!($v), $m)
    };
}
pub use es;

#[macro_export]
macro_rules! cs {
    ($v: expr) => {
        $v.chars().into_iter().collect()
    };
}
pub use cs;

#[macro_export]
macro_rules! v {
    ($s: literal) => {
        ValidatedValue::from_raw($s).unwrap()
    };
}
pub use v;

#[macro_export]
macro_rules! vs {
    ($s: literal) => {
        ValidatedValue::from_raw($s.to_string()).unwrap()
    };
}
pub use vs;

#[macro_export]
macro_rules! bvec {
    ($($v: expr),*) => {
        BoundedVec::from_vec(vec![$($v),*]).unwrap()
    };
}
pub use bvec;
