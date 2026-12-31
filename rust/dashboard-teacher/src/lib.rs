//! The dashboard for coaches and guild masters.

mod ai_card;
mod ai_parts;
mod ai_settings;
mod ai_setup_page;
mod answer_form;
mod assessment_form;
mod choice_lists_page;
mod columns;
mod columns_page;
mod connection_panel;
mod evaluation_page;
mod evaluation_parts;
mod evaluations_page;
mod evidence_timeline;
mod evidence_view;
mod feedback_page;
mod feedback_request_page;
mod management_page;
mod overview_page;
mod parts;
mod reading_panel;
mod review_sending;
mod settings_page;
mod shell;
mod staff_page;
mod start;
mod student_page;
mod students_page;
#[cfg(test)]
mod tests;

pub use start::{Dashboard, data_folder};
