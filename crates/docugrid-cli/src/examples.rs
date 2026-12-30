//! One example for each command (rule 9), shown in `dgd schema` and in the
//! descriptions of the tools.
//!
//! Every new command gets one here; those from before 2026-12-30 follow in
//! session 7 of `docs/gaps-4-9-notes.md`.

/// Commands with a line for `dgd run` that uses them. Without `cmd`, its
/// fields are the tool's arguments.
const EXAMPLES: &[(&str, &str)] = &[
    ("outline", r#"{"cmd":"outline","table":"Loans"}"#),
    (
        "add_text",
        r#"{"cmd":"add_text","under":"h-loans","text":"Loans are {Loans[Amount]} taka."}"#,
    ),
    (
        "paste",
        r#"{"cmd":"paste","under":"h-loans","html":"<p>Up <b>12%</b></p><table><tr><th>Branch<th>Loans<tr><td>Dhaka<td>1,250</table>"}"#,
    ),
    (
        "set_text_kind",
        r#"{"cmd":"set_text_kind","blocks":["p-loans"],"kind":"heading_2"}"#,
    ),
    (
        "format_text",
        r#"{"cmd":"format_text","blocks":["p-loans"],"words":"first loan","bold":true}"#,
    ),
    (
        "format_paragraphs",
        r#"{"cmd":"format_paragraphs","blocks":["p-loans"],"align":"justify","space_after_pt":6}"#,
    ),
    (
        "format_list",
        r#"{"cmd":"format_list","block":"l-steps","marker":"a)","level":2}"#,
    ),
    (
        "move_list_item",
        r#"{"cmd":"move_list_item","block":"l-steps","words":"Check the totals","inwards":true}"#,
    ),
    (
        "insert",
        r#"{"cmd":"insert","kind":"table","table":"Loans","after":"p-loans","caption":"Loans by branch"}"#,
    ),
    ("pivot_fields", r#"{"cmd":"pivot_fields","from":"Loans"}"#),
    (
        "add_pivot",
        r#"{"cmd":"add_pivot","from":"Loans","name":"By branch","rows":["Branch"],"values":["Sum of Amount"],"totals":"grand"}"#,
    ),
    (
        "change_pivot",
        r#"{"cmd":"change_pivot","pivot":"By branch","values":["Sum of Amount","Count"]}"#,
    ),
    // Those of `--tools small` that are older (rule 9), ahead of session 7.
    (
        "open_document",
        r#"{"cmd":"open_document","file":"C:\\Reports\\loans.dgd"}"#,
    ),
    (
        "replace",
        r#"{"cmd":"replace","text":"last year","with":"in 2025"}"#,
    ),
    ("undo", r#"{"cmd":"undo"}"#),
    (
        "calc_set_cell",
        r#"{"cmd":"calc_set_cell","sheet":"Data","row":2,"col":3,"input":"=B2*2"}"#,
    ),
    ("refresh_all", r#"{"cmd":"refresh_all"}"#),
    ("save", r#"{"cmd":"save"}"#),
    (
        "export_pdf",
        r#"{"cmd":"export_pdf","preset":"digital","file":"C:\\Reports\\loans.pdf"}"#,
    ),
];

/// The example of the command called `name`.
#[must_use]
pub fn example(name: &str) -> Option<&'static str> {
    EXAMPLES.iter().find(|(n, _)| *n == name).map(|(_, e)| *e)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use docugrid_core::ipc::Request;

    use super::*;

    #[test]
    fn every_example_is_a_request_of_its_command() {
        for (name, line) in EXAMPLES {
            // `file` is for dgd and the tools, not for the app.
            let mut value: serde_json::Value = serde_json::from_str(line).unwrap();
            value.as_object_mut().unwrap().remove("file");
            let request: Request = serde_json::from_value(value).unwrap();
            assert_eq!(crate::policy::policy(&request).0, *name);
        }
    }
}
