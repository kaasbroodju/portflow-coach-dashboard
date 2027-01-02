//! The dashboard for coaches and guild masters.

mod ahead_settings;
mod ai_card;
mod ai_parts;
mod ai_settings;
mod ai_setup_page;
mod answer_form;
mod assessment_form;
mod charts;
mod choice_lists_page;
mod colour_settings;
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
mod index_settings;
mod layout_settings;
mod level_colours;
mod management_page;
mod my_assessments_page;
mod overview_page;
mod parts;
mod questions_page;
mod reading_panel;
mod review_sending;
mod settings_page;
mod shell;
mod sidebar;
mod staff_page;
mod start;
mod student_page;
mod student_table;
mod students_page;
#[cfg(test)]
mod tests;
mod theme_card;
mod theme_settings;
mod user_menu;

pub use start::{Dashboard, data_folder};
