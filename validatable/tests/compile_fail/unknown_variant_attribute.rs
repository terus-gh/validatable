use validatable::*;

#[derive(Validatable)]
enum Status<F: FieldFamily> {
    #[validatable(default = 9)]
    Active { id: Field<F, u8> },
    Inactive,
}

fn main() {}
