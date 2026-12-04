use panel::normalize_path;

#[test]
fn prefix_normalizes() {
    let cases = [
        ("", "/admin"),
        ("admin/", "/admin"),
        ("/backoffice/", "/backoffice"),
        ("/a/b", "/a/b"),
    ];
    for (input, expected) in cases {
        assert_eq!(normalize_path(input), expected, "normalize_path({input:?})");
    }
}
