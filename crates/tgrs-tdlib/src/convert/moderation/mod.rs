//! Conversions for moderation / reporting results.

use tdlib_rs::enums::ReportChatResult;
use tgrs_core::model::{ReportOption, ReportStep};

/// Converts a TDLib [`ReportChatResult`] into [`ReportStep`].
pub fn report_step_from_td(result: ReportChatResult) -> ReportStep {
    match result {
        ReportChatResult::Ok => ReportStep::Done,
        ReportChatResult::OptionRequired(required) => ReportStep::ChooseOption {
            title: required.title,
            options: required
                .options
                .into_iter()
                .map(|option| ReportOption {
                    id: option.id,
                    text: option.text,
                })
                .collect(),
        },
        ReportChatResult::TextRequired(required) => ReportStep::WriteText {
            option_id: required.option_id,
            optional: required.is_optional,
        },
        ReportChatResult::MessagesRequired => ReportStep::NeedsMessages,
    }
}
