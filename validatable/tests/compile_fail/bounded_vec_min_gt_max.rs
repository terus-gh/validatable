use validatable::BoundedVec;

fn main() {
    let _ = BoundedVec::<u8, 5, 2>::from_vec(vec![1, 2, 3]);
}
