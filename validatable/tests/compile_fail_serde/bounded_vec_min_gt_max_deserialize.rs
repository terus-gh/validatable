use validatable::BoundedVec;

fn main() {
    let _: Result<BoundedVec<u8, 5, 2>, _> = serde_json::from_str("[1, 2, 3]");
}
