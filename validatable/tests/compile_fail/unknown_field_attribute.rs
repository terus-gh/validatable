use validatable::*;

#[derive(Validatable)]
struct Test<F: FieldFamily> {
    #[validatable(unknown)]
    field1: Field<F, u8>,
}

fn main() {}
