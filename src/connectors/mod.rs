mod adf;
mod github;
mod gitlab;
pub(crate) mod jira;
pub(crate) mod redmine;

use gittask::{Comment, Label, Subtask, Task};
use crate::connectors::github::GithubRemoteConnector;
use crate::connectors::gitlab::GitlabRemoteConnector;
use crate::connectors::jira::JiraRemoteConnector;
use crate::connectors::redmine::RedmineRemoteConnector;

#[derive(Debug, Clone, PartialEq)]
pub enum RemoteTaskState {
    All,
    Open(String, String),
    Closed(String, String),
}

/// Properties a connector fills itself; a custom field cannot be mapped onto one of them.
pub(crate) const BUILT_IN_PROPERTIES: [&str; 7] = ["id", "name", "description", "status", "created", "author", "project_id"];

/// Derives a property name from a remote field name: `Story point estimate` becomes
/// `story_point_estimate`.
pub(crate) fn property_name(field_name: &str) -> String {
    let mut name = String::new();
    for c in field_name.chars() {
        if c.is_alphanumeric() {
            name.extend(c.to_lowercase());
        } else if !name.is_empty() && !name.ends_with('_') {
            name.push('_');
        }
    }
    let name = name.trim_end_matches('_');
    if name.is_empty() { "field".to_string() } else { name.to_string() }
}

/// A custom field of a remote project, as it is mapped to a task property.
#[derive(Debug, Clone, PartialEq)]
pub struct RemoteField {
    pub property: String,
    pub id: String,
    pub kind: String,
    pub name: String,
}

pub trait RemoteConnector {
    fn type_name(&self) -> &str;
    fn get_config_options(&self) -> Option<Vec<String>> {
        None
    }
    /// The default remote target (user/repo, domain/project...) for a git remote URL.
    fn supports_remote(&self, url: &str) -> Option<(String, String)>;
    /// All remote targets for a git remote URL. Connectors that manage several projects
    /// at once (e.g. Jira) override this; the default target comes first.
    fn supports_remotes(&self, url: &str) -> Vec<(String, String)> {
        self.supports_remote(url).into_iter().collect()
    }
    /// Whether the connector can serve several projects from a single repository.
    fn supports_multiple_projects(&self) -> bool {
        false
    }
    fn remote_for_project(&self, url: &str, project: &str) -> Option<(String, String)> {
        self.supports_remotes(url).into_iter().find(|(_, p)| p.eq_ignore_ascii_case(project))
    }
    fn label_names_are_case_sensitive(&self) -> bool {
        true
    }

    fn same_description(&self, local: &str, remote: &str) -> bool {
        local == remote
    }

    /// With `with_subtasks`, a connector that learns the subtasks while listing sets them
    /// on the tasks; a task returned without subtasks gets them from `list_remote_subtasks`.
    fn list_remote_tasks(&self, user: &String, repo: &String, with_comments: bool, with_labels: bool, with_subtasks: bool, limit: Option<usize>, state: RemoteTaskState, task_statuses: &Vec<String>) -> Result<Vec<Task>, String>;
    fn get_remote_task(&self, user: &String, repo: &String, task_id: &String, with_comments: bool, with_labels: bool, task_statuses: &Vec<String>) -> Result<Option<Task>, String>;
    fn create_remote_task(&self, user: &String, repo: &String, task: &Task) -> Result<String, String>;
    fn create_remote_comment(&self, user: &String, repo: &String, task_id: &String, comment: &Comment) -> Result<String, String>;
    fn create_remote_label(&self, user: &String, repo: &String, task_id: &String, label: &Label) -> Result<(), String>;
    fn update_remote_task(&self, user: &String, repo: &String, task: &Task, labels: Option<&Vec<Label>>, state: RemoteTaskState) -> Result<(), String>;
    fn update_remote_comment(&self, user: &String, repo: &String, task_id: &String, comment_id: &String, text: &String) -> Result<(), String>;
    fn delete_remote_task(&self, user: &String, repo: &String, task_id: &String) -> Result<(), String>;
    fn delete_remote_comment(&self, user: &String, repo: &String, task_id: &String, comment_id: &String) -> Result<(), String>;
    fn delete_remote_label(&self, user: &String, repo: &String, task_id: &String, name: &String) -> Result<(), String>;

    fn supports_subtasks(&self) -> bool {
        false
    }

    fn supports_labels(&self) -> bool {
        true
    }

    /// Whether remote issues have statuses of their own. Without them an issue is only
    /// open or closed, and every local status of that kind is in sync with it.
    fn supports_statuses(&self) -> bool {
        true
    }

    /// The config option holding the custom field mapping (`property=field:type,...`).
    fn fields_config_option(&self) -> Option<String> {
        None
    }

    /// Whether custom task properties are synchronized with remote custom fields.
    /// Without it a custom property is local only and never a reason to update the remote task.
    fn supports_custom_properties(&self) -> bool {
        self.fields_config_option().is_some()
    }

    /// The custom fields in use on the remote project that can be synchronized as task properties.
    #[allow(unused)]
    fn discover_remote_fields(&self, user: &String, repo: &String) -> Result<Vec<RemoteField>, String> {
        Err(format!("Custom fields are not supported for {}", self.type_name()))
    }

    #[allow(unused)]
    fn list_remote_subtasks(&self, user: &String, repo: &String, task_id: &String, task_statuses: &Vec<String>) -> Result<Vec<Subtask>, String> {
        Err(format!("Subtasks are not supported for {}", self.type_name()))
    }

    #[allow(unused)]
    fn create_remote_subtask(&self, user: &String, repo: &String, task_id: &String, subtask: &Subtask, is_done: bool) -> Result<String, String> {
        Err(format!("Subtasks are not supported for {}", self.type_name()))
    }

    #[allow(unused)]
    fn update_remote_subtask(&self, user: &String, repo: &String, task_id: &String, subtask: &Subtask, is_done: bool) -> Result<(), String> {
        Err(format!("Subtasks are not supported for {}", self.type_name()))
    }

    #[allow(unused)]
    fn delete_remote_subtask(&self, user: &String, repo: &String, task_id: &String, subtask_id: &String) -> Result<(), String> {
        Err(format!("Subtasks are not supported for {}", self.type_name()))
    }
}

const CONNECTORS: [&dyn RemoteConnector; 4] = [
    &GithubRemoteConnector,
    &GitlabRemoteConnector,
    &JiraRemoteConnector,
    &RedmineRemoteConnector,
];

pub type RemoteTarget = (Box<&'static dyn RemoteConnector>, String, String);

/// Find connectors that can serve the given git remotes.
///
/// When `project` is set, every target of every connector is considered and only those
/// whose project (the second element, e.g. repo name or Jira project key) matches are returned.
/// When `all_projects` is set, every target is returned; otherwise only the default target
/// of each connector is returned, which is the historic single-project behaviour.
pub fn get_matching_remote_connectors(remotes: Vec<String>,
                                      connector_type: &Option<String>,
                                      project: &Option<String>,
                                      all_projects: bool,
) -> Vec<RemoteTarget> {
    let mut result: Vec<RemoteTarget> = vec![];

    for remote in remotes {
        for connector in CONNECTORS {
            if let Some(connector_type) = connector_type {
                if connector_type != connector.type_name() {
                    continue;
                }
            }

            let targets = match project {
                Some(project) => connector.remote_for_project(&remote, project).into_iter().collect(),
                None if all_projects => connector.supports_remotes(&remote),
                None => connector.supports_remote(&remote).into_iter().collect(),
            };

            for (user, repo) in targets {
                let duplicate = result.iter().any(|(c, u, r)| {
                    c.type_name() == connector.type_name() && *u == user && *r == repo
                });
                if !duplicate {
                    result.push((Box::new(connector), user, repo));
                }
            }
        }
    }

    result
}

#[cfg(test)]
pub(crate) fn connector_by_type(type_name: &str) -> Option<&'static dyn RemoteConnector> {
    CONNECTORS.into_iter().find(|connector| connector.type_name() == type_name)
}

pub(crate) fn get_config_options_from_connectors() -> Vec<String> {
    CONNECTORS
        .iter()
        .filter_map(|c| c.get_config_options())
        .flatten()
        .collect()
}

pub(crate) fn normalize_status_name(name: &str) -> String {
    name.chars()
        .filter(|c| !matches!(c, ' ' | '_' | '-'))
        .flat_map(char::to_lowercase)
        .collect()
}

pub(crate) fn status_names_match(a: &str, b: &str) -> bool {
    normalize_status_name(a) == normalize_status_name(b)
}

#[cfg(test)]
mod tests {
    use super::{normalize_status_name, status_names_match};

    #[test]
    fn status_names_match_ignores_case_and_separators() {
        assert!(status_names_match("IN_PROGRESS", "In Progress"));
        assert!(status_names_match("in-progress", "InProgress"));
        assert_eq!(normalize_status_name("in-progress"), "inprogress");
        assert!(!status_names_match("OPEN", "New"));
    }
}
