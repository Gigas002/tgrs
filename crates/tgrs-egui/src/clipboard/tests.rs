use egui::OpenUrl;

use super::*;

#[test]
fn only_copied_text_is_taken() {
    let mut output = FullOutput::default();
    let link = OutputCommand::OpenUrl(OpenUrl::new_tab("https://example.org"));
    output.platform_output.commands = vec![
        OutputCommand::CopyText("first".into()),
        link.clone(),
        OutputCommand::CopyText("last".into()),
    ];
    assert_eq!(take_copied(&mut output).unwrap(), "last");
    assert_eq!(output.platform_output.commands, [link]);
    assert!(take_copied(&mut output).is_none());
}
