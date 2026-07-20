use validatable::*;

#[derive(Validatable, PartialEq, Clone, Debug)]
#[validatable(custom_validate)]
struct UserId(Validated<u64, Trim, UnsignedValueMin<0>>);

fn main() {}
