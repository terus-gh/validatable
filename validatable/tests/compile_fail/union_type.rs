use validatable::*;

#[derive(Validatable)]
union Test<F: FieldFamily> {
    field1: std::mem::ManuallyDrop<Field<F, u8>>,
}

fn main() {}
