use super::*;
use crate::theme::tests::read;

#[test]
fn a_theme_says_what_a_field_is() {
    let (theme, warnings) = read("[forms]\nfields = 'underlined'\ntext_size = 16\nreveal = false");
    assert_eq!(warnings, [""; 0]);
    assert_eq!(
        theme.forms,
        Forms {
            fields: Fields::Underlined,
            text_size: Some(16.0),
            reveal: false,
        }
    );
    let (theme, warnings) =
        read("[forms]\nfields = 'round'\ntext_size = 900\nreveal = 2\nlabels = 1");
    assert_eq!(theme.forms, Forms::default());
    assert_eq!(warnings.len(), 4, "{warnings:?}");
}
