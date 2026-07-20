use validatable::*;

#[derive(Validatable, PartialEq, Clone, Debug)]
struct UserId(#[validatable(default = 1)] Validated<u64, Trim, UnsignedValueMin<0>>);

fn main() {}
