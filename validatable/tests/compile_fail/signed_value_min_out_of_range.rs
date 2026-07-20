use validatable::*;

fn main() {
    let _ = <SignedValueMin<-200> as Validator<i8>>::validate(5);
}
