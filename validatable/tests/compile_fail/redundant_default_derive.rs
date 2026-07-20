use validatable::*;

#[derive(Validatable, Default, PartialEq, Clone, Debug)]
struct Item<F: FieldFamily> {
    count: Field<F, u32>,
}

fn main() {}
