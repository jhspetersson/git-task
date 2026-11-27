mod connectors;
mod operations;
mod property;
mod status;
mod util;

extern crate gittask;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::operations::{task_clear, task_create, task_delete, task_edit, task_export, task_get, task_import, task_list, task_pull, task_push, task_replace, task_set, task_show, task_stats, task_status, task_unset};
use crate::operations::comment::*;
use crate::operations::config::*;
use crate::operations::config::properties::*;
use crate::operations::config::status::*;
use crate::operations::label::*;
use crate::operations::subtask::*;

#[derive(Parser)]
#[command(version, about = "Local-first task manager/bug tracker within your git repository which can sync issues from/to GitHub, Gitlab, Jira Cloud and Redmine.", arg_required_else_help(true))]
struct Args {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// List all tasks
    List {
        /// Filter by status (by default: o - OPEN, i - IN_PROGRESS, c - CLOSED)
        #[arg(short, long, value_delimiter = ',')]
        status: Option<Vec<String>>,
        /// Filter by keyword
        #[arg(short, long)]
        keyword: Option<String>,
        /// Newer than date, YYYY-MM-DD, inclusive
        #[arg(short, long)]
        from: Option<String>,
        /// Older than date, YYYY-MM-DD, inclusive
        #[arg(short, long)]
        until: Option<String>,
        /// Filter by author
        #[arg(long)]
        author: Option<String>,
        /// Comma-separated list of columns
        #[arg(short, long, value_delimiter = ',')]
        columns: Option<Vec<String>>,
        /// Show column headers
        #[arg(long)]
        headers: bool,
        /// Soring by one or more task properties, e.g. --sort "author, created desc"
        #[arg(long, value_delimiter = ',')]
        sort: Option<Vec<String>>,
        /// Limit displayed task count
        #[arg(short, long)]
        limit: Option<usize>,
        /// Filter by expression, e.g. --filter 'status == "OPEN" && priority > 1'
        #[arg(long)]
        filter: Option<String>,
        /// Disable colors
        #[arg(long)]
        no_color: bool,
    },
    /// Show a task with all properties
    Show {
        /// task ID
        id: String,
        /// Order of comments by creation time: asc (oldest first) or desc (newest first)
        #[arg(long, value_name = "ORDER", value_parser = ["asc", "desc"], ignore_case = true)]
        comments_sort: Option<String>,
        /// Disable colors
        #[arg(long)]
        no_color: bool,
    },
    /// Create a new task
    #[clap(visible_aliases(["add", "new"]))]
    Create {
        /// task name
        name: String,
        /// task description
        description: Option<String>,
        /// Skip editing description in the editor
        #[arg(short, long, conflicts_with = "description")]
        no_desc: bool,
        /// Also push task to the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
    /// Update task status
    Status {
        /// one or more task IDs (comma separated, including ranges like 1..10)
        #[clap(required = true)]
        ids: String,
        /// status (by default: o - OPEN, i - IN_PROGRESS, c - CLOSED)
        #[clap(required = true)]
        status: String,
        /// Create the status if it is not configured yet
        #[arg(short, long)]
        create: bool,
        /// Also push task(s) to the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
        /// Disable colors
        #[arg(long)]
        no_color: bool,
    },
    /// Get a property
    Get {
        /// task ID
        id: String,
        /// property name
        prop_name: String,
    },
    /// Set a property
    Set {
        /// one or more task IDs (comma separated, including ranges like 1..10)
        #[clap(required = true)]
        ids: String,
        /// property name
        prop_name: String,
        /// property value
        value: String,
        /// Also push task to the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Overwrite an existing task when changing the ID
        #[arg(short, long)]
        force: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
        /// Disable colors
        #[arg(long)]
        no_color: bool,
    },
    /// Search and replace within property values 
    Replace {
        /// one or more task IDs (comma separated, including ranges like 1..10)
        #[clap(required = true)]
        ids: String,
        /// property name
        #[clap(required = true)]
        prop_name: String,
        /// string to search
        #[clap(required = true)]
        search: String,
        /// replace with
        #[clap(required = true)]
        replace: String,
        /// Treat search and replace strings as regular expressions
        #[arg(alias = "rx", long)]
        regex: bool,
        /// Also push task(s) to the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
        /// Disable colors
        #[arg(long)]
        no_color: bool,
    },
    /// Delete a property
    Unset {
        /// one or more task IDs (comma separated, including ranges like 1..10)
        ids: String,
        /// property name
        prop_name: String,
    },
    /// Edit a property
    Edit {
        /// task ID
        id: String,
        /// property name
        prop_name: String,
        /// Overwrite an existing task when changing the ID
        #[arg(short, long)]
        force: bool,
    },
    /// Add or delete comments
    Comment {
        #[command(subcommand)]
        subcommand: CommentCommand,
    },
    /// Add, update or delete subtasks
    #[clap(visible_aliases(["sub", "subtasks"]))]
    Subtask {
        #[command(subcommand)]
        subcommand: SubtaskCommand,
    },
    /// Add, update or delete labels
    #[clap(visible_aliases(["lab", "lbl"]))]
    Label {
        #[command(subcommand)]
        subcommand: LabelCommand,
    },
    /// Import tasks from a source
    Import {
        /// one or more task IDs (comma separated, including ranges like 1..10)
        ids: Option<String>,
        /// Input format (only JSON is currently supported)
        #[arg(short, long)]
        format: Option<String>,
    },
    /// Export tasks
    Export {
        /// one or more task IDs (comma separated, including ranges like 1..10)
        ids: Option<String>,
        /// Filter by status (by default: o - OPEN, i - IN_PROGRESS, c - CLOSED)
        #[arg(short, long, value_delimiter = ',')]
        status: Option<Vec<String>>,
        /// Limit exported task count
        #[arg(short, long)]
        limit: Option<usize>,
        /// Output format (only JSON is currently supported)
        #[arg(short, long)]
        format: Option<String>,
        /// Prettify output
        #[arg(short, long)]
        pretty: bool,
    },
    /// Pull tasks from a remote source (e.g., GitHub)
    Pull {
        /// one or more task IDs (comma separated, including ranges like 1..10)
        ids: Option<String>,
        /// Limit the total count of imported tasks (across all projects when several are pulled)
        #[arg(short, long, conflicts_with = "ids")]
        limit: Option<usize>,
        /// Import only issues with this status
        #[arg(short, long, conflicts_with = "ids")]
        status: Option<String>,
        /// Import only open issues
        #[arg(long, conflicts_with_all = ["ids", "status"])]
        open: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
        /// Don't import task comments
        #[arg(long, aliases = ["nc"])]
        no_comments: bool,
        /// Don't import task labels
        #[arg(long, aliases = ["nl"])]
        no_labels: bool,
        /// Don't import task subtasks
        #[arg(long, aliases = ["ns"])]
        no_subtasks: bool,
    },
    /// Push task status to the remote source (e.g., GitHub)
    Push {
        /// one or more task IDs (comma separated, including ranges like 1..10)
        ids: String,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
        /// Don't create task comments
        #[arg(short, long)]
        no_comments: bool,
        /// Don't create task labels
        #[arg(long, aliases = ["nl"])]
        no_labels: bool,
        /// Don't sync task subtasks
        #[arg(long, aliases = ["ns"])]
        no_subtasks: bool,
        /// Disable colors
        #[arg(long)]
        no_color: bool,
    },
    /// Show total task count and count by status
    Stats {
        /// Disable colors
        #[arg(long)]
        no_color: bool,
    },
    /// Delete one or several tasks at once
    #[clap(visible_aliases(["del", "remove", "rem"]))]
    Delete {
        /// one or more task IDs (comma separated, including ranges like 1..10)
        #[clap(required = true)]
        ids: Option<String>,
        /// Delete by status (by default: o - OPEN, i - IN_PROGRESS, c - CLOSED)
        #[arg(short, long, value_delimiter = ',', conflicts_with = "ids", required_unless_present = "ids")]
        status: Option<Vec<String>>,
        /// Also delete task from the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
    /// Delete all tasks
    Clear,
    /// Set configuration parameters
    #[clap(visible_aliases(["cfg"]))]
    Config {
        #[command(subcommand)]
        subcommand: ConfigCommand,
    },
}

#[derive(Subcommand)]
enum CommentCommand {
    /// Add a comment
    #[clap(visible_aliases(["create", "new"]))]
    Add {
        /// task ID
        task_id: String,
        /// comment text
        text: Option<String>,
        /// Also push comment to the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
    /// Set text for a comment
    Set {
        /// task ID
        task_id: String,
        /// comment ID
        comment_id: String,
        /// comment text
        text: String,
        /// Also update comment on the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
    /// Edit a comment
    Edit {
        /// task ID
        task_id: String,
        /// comment ID
        comment_id: String,
        /// Also update comment on the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
    /// Delete a comment
    #[clap(visible_aliases(["del", "remove", "rem"]))]
    Delete {
        /// task ID
        task_id: String,
        /// comment ID
        comment_id: String,
        /// Also delete comment from the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
}

#[derive(Subcommand)]
enum SubtaskCommand {
    /// Add a subtask
    #[clap(visible_aliases(["create", "new"]))]
    Add {
        /// parent task ID
        task_id: String,
        /// subtask name
        name: Option<String>,
        /// subtask status (defaults to the starting status)
        #[arg(short, long)]
        status: Option<String>,
        /// Also push subtask to the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
    /// Set a property of a subtask (name, status or custom)
    Set {
        /// parent task ID
        task_id: String,
        /// subtask ID
        subtask_id: String,
        /// property name (name, status or custom)
        prop_name: String,
        /// property value
        value: String,
        /// Also push subtask to the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
    /// Delete a property from a subtask
    Unset {
        /// parent task ID
        task_id: String,
        /// subtask ID
        subtask_id: String,
        /// property name
        prop_name: String,
    },
    /// Edit a subtask property in the editor
    Edit {
        /// parent task ID
        task_id: String,
        /// subtask ID
        subtask_id: String,
        /// property name (defaults to name)
        prop_name: Option<String>,
    },
    /// List subtasks of a task
    List {
        /// parent task ID
        task_id: String,
        /// Disable colors
        #[arg(long)]
        no_color: bool,
    },
    /// Delete a subtask
    #[clap(visible_aliases(["del", "remove", "rem"]))]
    Delete {
        /// parent task ID
        task_id: String,
        /// subtask ID
        subtask_id: String,
        /// Also delete subtask from the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
}

#[derive(Subcommand)]
enum LabelCommand {
    /// Add a label
    #[clap(visible_aliases(["create", "new"]))]
    Add {
        /// task ID
        task_id: String,
        /// label name
        name: String,
        /// label color
        color: Option<String>,
        /// Label description
        #[arg(short, long, aliases = ["desc"])]
        description: Option<String>,
        /// Also push label to the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
    /// Delete a label
    #[clap(visible_aliases(["del", "remove", "rem"]))]
    Delete {
        /// task ID
        task_id: String,
        /// label name
        name: String,
        /// Also delete label from the remote source (e.g., GitHub)
        #[arg(short, long)]
        push: bool,
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
}

#[derive(Subcommand)]
enum ConfigCommand {
    /// Get configuration parameter
    Get {
        /// parameter name
        param: String,
    },
    /// Set configuration parameter
    Set {
        /// parameter name
        param: String,
        /// parameter value
        value: String,
        /// Remove old tasks ref after update
        #[arg(long = "move")]
        move_ref: bool,
        /// Overwrite the target ref if it already exists (when setting task.ref)
        #[arg(long)]
        force: bool,
        /// Prefix numeric task IDs with the default Jira project (when setting task.jira.projects)
        #[arg(long)]
        rename_tasks: bool,
    },
    /// List configuration parameters
    List,
    /// Configure task statuses
    Status {
        #[command(subcommand)]
        subcommand: StatusCommand,
    },
    /// Configure task properties
    #[clap(visible_aliases(["props", "prop"]))]
    Properties {
        #[command(subcommand)]
        subcommand: PropertiesCommand,
    },
    /// Configure connectors
    Connectors {
        #[command(subcommand)]
        subcommand: ConnectorsCommand,
    },
    /// Custom fields of the remote project (e.g. Jira) synchronized as task properties
    Fields {
        #[command(subcommand)]
        subcommand: FieldsCommand,
    },
}

#[derive(Subcommand)]
pub(crate) enum FieldsCommand {
    /// Show the custom fields in use on the remote project and their task properties
    List {
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
    /// Save the discovered mapping to the connector's config option (e.g. task.jira.fields)
    Save {
        /// Use this remote if there are several of them
        #[arg(short, long)]
        remote: Option<String>,
        /// Use this remote connector (github, gitlab, jira, redmine)
        #[arg(long = "connector", aliases = ["conn"])]
        connector_type: Option<String>,
        /// Use this project if the connector manages several (e.g. Jira)
        #[arg(long)]
        project: Option<String>,
    },
}

#[derive(Subcommand)]
#[clap(visible_aliases(["conns", "conn"]))]
pub(crate) enum ConnectorsCommand {
    /// List configured connectors
    List {
        /// remote name
        name: Option<String>,
    },
}

#[derive(Subcommand)]
enum StatusCommand {
    /// Add a status
    #[clap(visible_aliases(["create", "new"]))]
    Add {
        /// status name
        name: String,
        /// status shortcut
        shortcut: String,
        /// status color
        color: String,
        /// is it a final status?
        is_done: Option<bool>,
    },
    /// Delete a status
    #[clap(visible_aliases(["del", "remove", "rem"]))]
    Delete {
        /// status name
        name: String,
        /// Delete a status even there are tasks that have it
        #[arg(short, long)]
        force: bool,
    },
    /// Get task status parameter
    Get {
        /// status name
        name: String,
        /// status parameter
        param: String,
    },
    /// Set task status parameter
    Set {
        /// status name
        name: String,
        /// status parameter
        param: String,
        /// parameter value
        value: String,
    },
    /// List task statuses
    List,
    /// Import task statuses from JSON
    Import,
    /// Export task statuses
    Export {
        /// Prettify output
        #[arg(short, long)]
        pretty: bool,
    },
    /// Reset status configuration to default
    Reset,
}

#[derive(Subcommand)]
enum PropertiesCommand {
    /// Add a property
    #[clap(visible_aliases(["create", "new"]))]
    Add {
        /// property name
        name: String,
        /// property value type (string, text, datetime or integer)
        value_type: String,
        /// property color
        color: String,
        /// property style
        #[arg(long, short)]
        style: Option<String>,
        /// property enum value and color pairs
        #[arg(long = "enum_value", num_args = 1..)]
        enum_values: Option<Vec<String>>,
        /// property conditional formatting
        #[arg(long = "cond_format", num_args = 1..)]
        cond_format: Option<Vec<String>>,
    },
    /// Delete a property
    #[clap(visible_aliases(["del", "remove", "rem"]))]
    Delete {
        /// property name
        name: String,
        /// Delete a property even there are tasks that have it
        #[arg(short, long)]
        force: bool,
    },
    /// Get task property parameter
    Get {
        /// property name
        name: String,
        /// property parameter (name, color or value_type)
        param: String,
    },
    /// Set task property parameter
    Set {
        /// property name
        name: String,
        /// property parameter (name, color or value_type)
        param: String,
        /// property value
        value: String,
    },
    /// Configure enum values of the property
    #[clap(visible_aliases(["enums"]))]
    Enum {
        #[command(subcommand)]
        subcommand: PropertiesEnumCommand,
    },
    /// Configure enum values of the property
    #[clap(visible_aliases(["cond"]))]
    CondFormat {
        #[command(subcommand)]
        subcommand: PropertiesCondFormatCommand,
    },
    /// List task properties
    List,
    /// Import task properties from JSON
    Import,
    /// Export task properties
    Export {
        /// Prettify output
        #[arg(short, long)]
        pretty: bool,
    },
    /// Reset properties configuration to default
    Reset,
}

#[derive(Subcommand)]
enum PropertiesEnumCommand {
    /// List enum values of a property
    List {
        /// property name
        name: String,
    },
    /// Add a property enum value
    #[clap(visible_aliases(["create", "new"]))]
    Add {
        /// property name
        name: String,
        /// property enum value
        enum_value_name: String,
        /// property enum color
        enum_value_color: String,
        /// property enum style (e.g., bold or underline)
        enum_value_style: Option<String>,
    },
    /// Get parameter of enum value
    Get {
        /// property name
        property: String,
        /// property enum value
        enum_value_name: String,
        /// parameter (color or style)
        parameter: String,
    },
    /// Set color for a property enum value
    Set {
        /// property name
        name: String,
        /// property enum value
        enum_value_name: String,
        /// property enum color
        enum_value_color: String,
        /// property enum color
        enum_value_style: Option<String>,
    },
    /// Delete a property enum value
    #[clap(visible_aliases(["del", "remove", "rem"]))]
    Delete {
        /// property name
        name: String,
        /// property enum value
        enum_value_name: String,
    },
}

#[derive(Subcommand)]
enum PropertiesCondFormatCommand {
    /// List conditional formatting of a property
    List {
        /// property name
        name: String,
    },
    /// Add a property conditional formatting
    #[clap(visible_aliases(["create", "new"]))]
    Add {
        /// property name
        name: String,
        /// conditional formatting expression
        cond_format_expr: String,
        /// conditional formatting color
        cond_format_color: String,
        /// conditional formatting style (e.g., bold or underline)
        cond_format_style: Option<String>,
    },
    /// Clear conditional formatting of a property
    Clear {
        /// property name
        name: String,
    },
}

fn main() -> ExitCode {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let _ = enable_ansi_support::enable_ansi_support();
    let args = Args::parse();
    let success = match args.command {
        Some(Command::List { status, keyword, filter, from, until, author, columns, headers, sort, limit, no_color }) => task_list(status, keyword, filter, from, until, author, columns, headers, sort, limit, no_color),
        Some(Command::Show { id, comments_sort, no_color }) => task_show(id, comments_sort, no_color),
        Some(Command::Create { name, description, no_desc, push, remote, connector_type: connector, project }) => task_create(name, description, no_desc, push, &remote, &connector, &project),
        Some(Command::Status { ids, status, create, push, remote, connector_type: connector, project, no_color }) => task_status(ids, status, create, push, &remote, &connector, &project, no_color),
        Some(Command::Get { id, prop_name }) => task_get(id, prop_name),
        Some(Command::Set { ids, prop_name, value, push, force, remote, connector_type: connector, project, no_color }) => task_set(ids, prop_name, value, push, force, &remote, &connector, &project, no_color),
        Some(Command::Replace { ids, prop_name, search, replace, regex, push, remote, connector_type: connector, project, no_color }) => task_replace(ids, prop_name, search, replace, regex, push, &remote, &connector, &project, no_color),
        Some(Command::Unset { ids, prop_name }) => task_unset(ids, prop_name),
        Some(Command::Edit { id, prop_name, force }) => task_edit(id, prop_name, force),
        Some(Command::Comment { subcommand }) => task_comment(subcommand),
        Some(Command::Subtask { subcommand }) => task_subtask(subcommand),
        Some(Command::Label { subcommand }) => task_label(subcommand),
        Some(Command::Import { ids, format }) => task_import(ids, format),
        Some(Command::Export { ids, status, limit, format, pretty }) => task_export(ids, status, limit, format, pretty),
        Some(Command::Pull { ids, limit, status, open, remote, connector_type: connector, project, no_comments, no_labels, no_subtasks }) => task_pull(ids, limit, status, open, &remote, &connector, &project, no_comments, no_labels, no_subtasks),
        Some(Command::Push { ids, remote, connector_type: connector, project, no_comments, no_labels, no_subtasks, no_color }) => task_push(ids, &remote, &connector, &project, no_comments, no_labels, no_subtasks, no_color),
        Some(Command::Stats { no_color }) => task_stats(no_color),
        Some(Command::Delete { ids, status, push, remote, connector_type: connector, project }) => task_delete(ids, status, push, &remote, &connector, &project),
        Some(Command::Clear) => task_clear(),
        Some(Command::Config { subcommand }) => task_config(subcommand),
        None => false
    };
    if success { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

fn task_comment(subcommand: CommentCommand) -> bool {
    match subcommand {
        CommentCommand::Add { task_id, text, push, remote, connector_type: connector, project } => task_comment_add(task_id, text, push, &remote, &connector, &project),
        CommentCommand::Set { task_id, comment_id, text, push, remote, connector_type: connector, project } => task_comment_set(task_id, comment_id, text, push, &remote, &connector, &project),
        CommentCommand::Edit { task_id, comment_id, push, remote, connector_type: connector, project } => task_comment_edit(task_id, comment_id, push, &remote, &connector, &project),
        CommentCommand::Delete { task_id, comment_id, push, remote, connector_type: connector, project } => task_comment_delete(task_id, comment_id, push, &remote, &connector, &project),
    }
}

fn task_subtask(subcommand: SubtaskCommand) -> bool {
    match subcommand {
        SubtaskCommand::Add { task_id, name, status, push, remote, connector_type: connector, project } =>
            task_subtask_add(task_id, name, status, push, &remote, &connector, &project),
        SubtaskCommand::Set { task_id, subtask_id, prop_name, value, push, remote, connector_type: connector, project } =>
            task_subtask_set(task_id, subtask_id, prop_name, value, push, &remote, &connector, &project),
        SubtaskCommand::Unset { task_id, subtask_id, prop_name } =>
            task_subtask_unset(task_id, subtask_id, prop_name),
        SubtaskCommand::Edit { task_id, subtask_id, prop_name } =>
            task_subtask_edit(task_id, subtask_id, prop_name),
        SubtaskCommand::List { task_id, no_color } =>
            task_subtask_list(task_id, no_color),
        SubtaskCommand::Delete { task_id, subtask_id, push, remote, connector_type: connector, project } =>
            task_subtask_delete(task_id, subtask_id, push, &remote, &connector, &project),
    }
}

fn task_label(subcommand: LabelCommand) -> bool {
    match subcommand {
        LabelCommand::Add { task_id, name, color, description, push, remote, connector_type: connector, project } => task_label_add(task_id, name, color, description, push, &remote, &connector, &project),
        LabelCommand::Delete { task_id, name, push, remote, connector_type: connector, project } => task_label_delete(task_id, name, push, &remote, &connector, &project),
    }
}

fn task_config(subcommand: ConfigCommand) -> bool {
    match subcommand {
        ConfigCommand::Get { param } => task_config_get(param),
        ConfigCommand::Set { param, value, move_ref, force, rename_tasks } => task_config_set(param, value, move_ref, force, rename_tasks),
        ConfigCommand::List => task_config_list(),
        ConfigCommand::Status { subcommand } => task_config_status(subcommand),
        ConfigCommand::Properties { subcommand } => task_config_properties(subcommand),
        ConfigCommand::Connectors { subcommand } => task_config_connectors(subcommand),
        ConfigCommand::Fields { subcommand } => task_config_fields(subcommand),
    }
}

fn task_config_fields(subcommand: FieldsCommand) -> bool {
    match subcommand {
        FieldsCommand::List { remote, connector_type, project } => task_config_fields_list(&remote, &connector_type, &project),
        FieldsCommand::Save { remote, connector_type, project } => task_config_fields_save(&remote, &connector_type, &project),
    }
}

fn task_config_connectors(subcommand: ConnectorsCommand) -> bool {
    match subcommand {
        ConnectorsCommand::List { name } => task_config_connectors_list(name),
    }
}

fn task_config_status(subcommand: StatusCommand) -> bool {
    match subcommand {
        StatusCommand::Add { name, shortcut, color, is_done } => task_config_status_add(name, shortcut, color, is_done),
        StatusCommand::Delete { name, force } => task_config_status_delete(name, force),
        StatusCommand::Get { name, param } => task_config_status_get(name, param),
        StatusCommand::Set { name, param, value } => task_config_status_set(name, param, value),
        StatusCommand::List => task_config_status_list(),
        StatusCommand::Import => task_config_status_import(),
        StatusCommand::Export { pretty } => task_config_status_export(pretty),
        StatusCommand::Reset => task_config_status_reset(),
    }
}

fn task_config_properties(subcommand: PropertiesCommand) -> bool {
    match subcommand {
        PropertiesCommand::Add { name, value_type, color, style, enum_values, cond_format } => task_config_properties_add(name, value_type, color, style, enum_values, cond_format),
        PropertiesCommand::Delete { name, force } => task_config_properties_delete(name, force),
        PropertiesCommand::Get { name, param } => task_config_properties_get(name, param),
        PropertiesCommand::Set { name, param, value } => task_config_properties_set(name, param, value),
        PropertiesCommand::Enum { subcommand } => task_config_properties_enum(subcommand),
        PropertiesCommand::CondFormat { subcommand } => task_config_properties_cond_format(subcommand),
        PropertiesCommand::List => task_config_properties_list(),
        PropertiesCommand::Import => task_config_properties_import(),
        PropertiesCommand::Export { pretty } => task_config_properties_export(pretty),
        PropertiesCommand::Reset => task_config_properties_reset(),
    }
}

fn task_config_properties_enum(subcommand: PropertiesEnumCommand) -> bool {
    match subcommand {
        PropertiesEnumCommand::List { name } => task_config_properties_enum_list(name),
        PropertiesEnumCommand::Add { name, enum_value_name, enum_value_color, enum_value_style } => task_config_properties_enum_add(name, enum_value_name, enum_value_color, enum_value_style),
        PropertiesEnumCommand::Get { property, enum_value_name, parameter } => task_config_properties_enum_get(property, enum_value_name, parameter),
        PropertiesEnumCommand::Set { name, enum_value_name, enum_value_color, enum_value_style } => task_config_properties_enum_set(name, enum_value_name, enum_value_color, enum_value_style),
        PropertiesEnumCommand::Delete { name, enum_value_name } => task_config_properties_enum_delete(name, enum_value_name),
    }
}

fn task_config_properties_cond_format(subcommand: PropertiesCondFormatCommand) -> bool {
    match subcommand {
        PropertiesCondFormatCommand::List { name } => task_config_properties_cond_format_list(name),
        PropertiesCondFormatCommand::Add { name, cond_format_expr, cond_format_color, cond_format_style } => task_config_properties_cond_format_add(name, cond_format_expr, cond_format_color, cond_format_style),
        PropertiesCondFormatCommand::Clear { name } => task_config_properties_cond_format_clear(name),
    }
}