//! Terms, skills and progress rules. Knows no window, SQL or HTTP.

mod assessment;
mod connection;
mod conversation;
mod evidence;
mod feedback_request;
mod fetch;
mod lef;
mod linking;
mod management;
mod names;
mod overview;
mod own_columns;
mod period;
mod progress;
mod requests;
mod review;
mod rich_text;
mod skills;
mod staff;
mod student_details;

pub use assessment::{
    AskedSkill, AssessmentStore, Draft, DraftSkill, EvaluationPage, Note, PortflowIds,
    ReceivedDetails, RequestState, StoredRequest, SubmitRole, long_moment,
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
pub use lef::{LevelText, level_text, skill_intro};
pub use linking::{Added, Followed, followed, link_choices, same_name, sure_match};
pub use management::{
    Count, DEFAULT_GUILD_COLOUR, GuildDetails, GuildMasterPreset, ListItem, ListKind,
    ListedStudent, Lists, ManagementStore, Phase, Semester, SquadDetails, Stored,
    default_display_name, open_ict, open_ict_guild_masters,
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
    Student, Week, full_assessment_requests, weeks,
};
pub use requests::{
    EvaluationStore, NoSkills, OpenRequest, RequestLine, Requester, RequestsToMe, StudentPage,
    colleague_requests, open_requests,
};
pub use review::{
    Criterion, CriterionEvaluation, Field, InPortflow, LevelId, NewContent, OwnReview, Plan,
    PortflowReviews, ReviewError, SendSummary, SummaryRow, to_html,
};
pub use rich_text::{Span, TextBlock, has_text, mentions, rich_text};
pub use skills::{Category, LEF, Skill, skill_of_goal};
pub use staff::{Assessor, MemberDetails, Role, Staff, StaffMember, StaffStore, names_from_lines};
pub use student_details::{
    KnownStudent, StudentChoices, StudentDetails, StudentDetailsStore, StudentExtras, StudentField,
    track_of_semester,
};
