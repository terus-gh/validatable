use validatable::*;

#[derive(Validatable)]
struct Test<F: FieldFamily> {
    #[validatable(default = 1)]
    #[validatable(default = 2)]
    field1: Field<F, u8>,
}

fn main() {}
