use validatable::BoundedVec;

fn main() {
    let v = BoundedVec::<u8, 2, 5>::from_vec(vec![1, 2, 3]).unwrap();
    assert_eq!(v.as_ref(), &vec![1, 2, 3]);
}
