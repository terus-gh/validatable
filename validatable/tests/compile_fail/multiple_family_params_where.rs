use validatable::*;

#[derive(Validatable)]
struct Test<F: FieldFamily, G>
where
    G: FieldFamily,
{
    field1: Field<F, u8>,
    field2: Field<G, u8>,
}

fn main() {}
