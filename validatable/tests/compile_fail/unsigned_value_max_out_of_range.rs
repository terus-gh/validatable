use validatable::*;

fn main() {
    let _ = <UnsignedValueMax<300> as Validator<u8>>::validate(5);
}
