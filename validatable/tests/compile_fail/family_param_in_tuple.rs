use validatable::*;

#[derive(Validatable)]
struct Test<F: FieldFamily> {
    field1: (Field<F, u8>, bool),
}

fn main() {}
