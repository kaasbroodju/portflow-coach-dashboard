//! Terms, skills and progress rules. Knows no window, SQL or HTTP.

mod ai;
mod asking;
mod assessment;
mod charts;
mod connection;
mod conversation;
mod evidence;
mod feedback_request;
mod fetch;
mod known_people;
mod layout;
mod lef;
mod level_colours;
mod linking;
mod management;
mod markdown;
mod menu;
mod my_assessments;
mod names;
mod overview;
mod own_columns;
mod period;
mod progress;
mod requests;
mod review;
mod rich_text;
mod search_index;
mod searching;
mod skills;
mod staff;
mod student_details;
mod themes;
mod workload;

pub use ai::{
    AiMessage, AiPhase, AiProgress, AiQuestion, AiReading, AiRequest, AiSkill, AiStore, AiWork,
    ContentPart, EarlierEvaluation, EvidenceContent, EvidenceContents, LaptopLimits, LogLine,
    LogTopic, LoggedLine, Material, MaterialImage, MaterialSize, NamedEvidence, OLLAMA_URL,
    PREVIOUS_INSTRUCTION, RECOMMENDED_MODEL, SavedOverview, SavedSkill, SavedText, SentCounts,
    TESTED_MODELS, TestedModel, Turn, additions, asks_for_a_level, checked_answer, default_model,
    duration, extended_instruction, instruction, is_model_name, log_text, model_label, ollama_url,
    reset_instruction, save_addition, save_default_model, save_instruction, save_ollama_url,
    standard_instruction, trial_question,
};
pub use asking::{
    AskedQuestion, AskingStore, AskingTalk, Card, CardContent, CardStore, EvaluationCard,
    EvidenceCard, EvidenceTalk, Fit, FoundResult, OwnText, QuestionEnd, QuestionState, Said,
    SearchStep, Shown, StepText, StudentLine, busy_text, estimate, found_lines, show, shown_answer,
    talk_title,
};
pub use assessment::{
    AskedSkill, AssessmentStore, Draft, DraftSkill, EvaluationPage, Note, PortflowIds,
    ReceivedDetails, RequestState, StoredRequest, SubmitRole, long_moment,
};
pub use charts::{
    Dot, SWARM_RADIUS, SWARM_WIDTH, Swarm, WeekCount, round_step, swarm, week_counts,
};
pub use connection::{
    ConnectionStore, Ownership, PortflowAccount, Session, Settings, StoreError, Token, TokenCheck,
};
pub use conversation::{
    Conversation, GeneralComment, Message, Roles, Selection, SkillConversation, StoredTexts,
    WrittenEvaluation,
};
pub use evidence::{
    CollectedEvidence, DownloadError, Evidence, EvidenceComment, EvidenceDetail, EvidenceFile,
    EvidenceKind, EvidenceRow, EvidenceStore, EvidenceTalks, EvidenceTimeline, Feedback,
    FeedbackRole, FeedbackSummary, FileDisplay, FileLinks, FoundComment, KeptFiles, Mark,
    PortflowEvidence, StudentEvidence, Talk, TalkMessage, local_day, skills_of_goals,
};
pub use feedback_request::{
    AskedComment, AskedGoal, FeedbackAnswer, FeedbackComment, FeedbackDetails, FeedbackInvitation,
    FeedbackLine, FeedbackOn, FeedbackPage, FeedbackRequest, FeedbackRequests, FeedbackStore,
    GENERAL, GoalAnswer, Invitee, InviteeStatus, PortflowFeedback, RECENT_DAYS, ShownFeedback,
    ShownGoal, ShownInvitee, is_recent, use_feedback_requests, uses_feedback_requests,
};
pub use fetch::{
    FeedbackItem, FetchError, Fetched, Goal, InvitationCounts, NewEvaluation, Outcome,
    PortflowStudents, ReceivedRequest, RequestResults, Review, ReviewRequest, SharedStudent,
    StudentStore, TrackedStudent, is_behind, moment,
};
pub use known_people::{
    KnownPeople, NameReplacements, Replacer, ShownNames, replace_names, restore_names,
};
pub use layout::{LaidOutPage, PageLayout, PagePart};
pub use lef::{LevelText, level_text, skill_intro};
pub use level_colours::{ColourScheme, LevelKind, SubmittedColour, SubmittedColours};
pub use linking::{Added, Followed, followed, link_choices, same_name, sure_match};
pub use management::{
    Count, DEFAULT_GUILD_COLOUR, GuildDetails, GuildMasterPreset, ListItem, ListKind,
    ListedStudent, Lists, ManagementStore, Phase, Semester, SquadDetails, Stored,
    default_display_name, open_ict, open_ict_guild_masters,
};
pub use markdown::markdown;
pub use menu::{SettingsItem, collapse_sidebar, is_sidebar_collapsed};
pub use my_assessments::{
    Answer, AnswerCounts, AskedAndGiven, AssessedStudent, AssessmentHistory, Denial, Deviation,
    Ribbon, Sankey, SankeyNode, SentRequest, sankey, show_all_assessments, shows_all_assessments,
};
pub use names::{initials, name_key, normalize_name};
pub use overview::{
    Choice, Column, Filters, Group, Grouping, Guild, GuildMasterOffer, Overview, OverviewStore,
    Person, Sort, SortKey, Squad, StudentGuild, StudentRow, StudentTable, Who, link_text,
};
pub use own_columns::{
    ChoiceList, ChoiceListKind, ColumnDetails, ColumnKind, ColumnStore, CustomColumn, CustomValue,
    Direction, ListedChoice, ListedColumn, check_column, choice_counts, column_counts,
};
pub use period::{Period, date_text};
pub use progress::{
    AssessedRequest, AssessedSkill, Assessment, Block, BlockKind, Cell, CellColour, Evaluation,
    Kind, NotCounted, PendingEvaluation, Progress, Rules, SelfAssessed, SelfAssessment, Signal,
    Slot, Student, Week, full_assessment_requests, hidden_kinds, toggle_kind, weeks,
};
pub use requests::{
    EvaluationStore, NoSkills, OpenRequest, RequestLine, Requester, RequestsToMe, StudentPage,
    colleague_requests, days_ago, hide_unready_requests, hides_unready_requests, open_requests,
};
pub use review::{
    Criterion, CriterionEvaluation, Field, InPortflow, LevelId, NewContent, OwnReview, Plan,
    PortflowReviews, ReviewError, SendSummary, SummaryRow, to_html,
};
pub use rich_text::{Span, TextBlock, has_text, mentions, plain_text, rich_text};
pub use search_index::{
    INDEX_MODEL, INDEX_MODELS, IndexCounts, IndexModel, IndexSource, IndexStore, IndexedStudent,
    Piece, ReadEvidence, Source, index_model, index_updated, is_index_model, joined_order,
    save_index_model, save_index_updated,
};
pub use searching::{
    SearchStore, SearchedComment, SearchedDraft, SearchedEvaluation, SearchedEvidence,
    SearchedNote, references, stem,
};
pub use skills::{Category, LEF, Skill, skill_of_goal};
pub use staff::{Assessor, MemberDetails, Role, Staff, StaffMember, StaffStore, names_from_lines};
pub use student_details::{
    KnownStudent, StudentChoices, StudentDetails, StudentDetailsStore, StudentExtras, StudentField,
    track_of_semester,
};
pub use themes::{
    CheckedTheme, RequestThemes, SkillThemes, Theme, ThemeDraft, ThemeMaterial, ThemeOutcome,
    ThemeProposal, ThemeResult, ThemeStore, WaitingRequest, is_literal, request_themes, text_parts,
};
pub use workload::{RequestHistory, WorkItem, WorkWeek, Workload};
