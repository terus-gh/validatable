#[test]
fn compile() {
    let t = trybuild::TestCases::new();
    t.pass("tests/compile_pass/*.rs");
    t.compile_fail("tests/compile_fail/*.rs");
    #[cfg(feature = "serde")]
    t.compile_fail("tests/compile_fail_serde/*.rs");
}
