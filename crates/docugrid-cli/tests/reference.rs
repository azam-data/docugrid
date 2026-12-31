//! Rule 9: `docs/command-reference.md` is what the code says.

use docugrid_cli::reference::reference;

const FILE: &str = include_str!("../../../docs/command-reference.md");

#[test]
fn the_command_reference_is_up_to_date() {
    let made = reference();
    let same = made.lines().eq(FILE.lines());
    assert!(same, "run `dgd reference > docs/command-reference.md`");
}
