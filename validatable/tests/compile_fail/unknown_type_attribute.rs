use validatable::*;

#[derive(Validatable)]
#[validatable(unknown)]
struct Test<F: FieldFamily> {
    field1: Field<F, u8>,
}

fn main() {}
