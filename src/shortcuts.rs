// Matches the Put accelerators in upstream Pd's tcl/pd_bindings.tcl.
pub fn put(key: &str, shift: bool) -> Option<(&'static str, &'static str)> {
    Some(match (key, shift) {
        ("1", false) => ("obj", ""),
        ("2", false) => ("msg", ""),
        ("3", false) => ("floatatom", "5 0 0 0 - - - 0"),
        ("4", false) => ("listbox", "20 0 0 0 - - - 0"),
        ("5", false) => ("text", ""),
        ("b", true) => (
            "obj",
            "bng 20 250 50 0 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000",
        ),
        ("t", true) => (
            "obj",
            "tgl 20 0 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000 0 1",
        ),
        ("n", true) => (
            "obj",
            "nbx 5 20 -1000 1000 0 0 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000 0 256",
        ),
        ("v", true) => (
            "obj",
            "vsl 20 128 0 127 0 0 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000 0 1",
        ),
        ("j", true) => (
            "obj",
            "hsl 128 20 0 127 0 0 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000 0 1",
        ),
        ("d", true) => (
            "obj",
            "vradio 20 1 0 8 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000 0",
        ),
        ("i", true) => (
            "obj",
            "hradio 20 1 0 8 empty empty empty 0 -8 0 10 #fcfcfc #000000 #000000 0",
        ),
        ("u", true) => (
            "obj",
            "vu 20 120 empty empty -1 -8 0 10 #404040 #000000 1 0",
        ),
        ("c", true) => (
            "obj",
            "cnv 15 100 60 empty empty panel 4 12 0 12 #e0e0e0 #000000 0",
        ),
        ("g", true) => ("graph", "new-graph"),
        ("a", true) => ("graph", "new-array"),
        _ => return None,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_upstream_put_accelerators_are_mapped() {
        for key in ["1", "2", "3", "4", "5"] {
            assert!(put(key, false).is_some());
        }
        for key in ["b", "t", "n", "v", "j", "d", "i", "u", "c", "g", "a"] {
            assert!(put(key, true).is_some());
        }
        assert!(put("v", false).is_none());
        assert!(put("c", false).is_none());
    }
}
