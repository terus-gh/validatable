use validatable::BoundedVec;

fn main() {
    let mut v = BoundedVec::<u8, 0, 3>::from_vec(vec![1]).unwrap();
    let _: &mut Vec<u8> = v.as_mut();
}
