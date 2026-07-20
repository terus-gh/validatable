use validatable::*;

#[derive(Validatable, PartialEq, Clone, Debug)]
struct Test<F: FieldFamily>
where
    Field<F, u8>: Clone,
{
    field1: Field<F, u8>,
}

fn main() {}
