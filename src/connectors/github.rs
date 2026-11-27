use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use futures_util::{StreamExt, TryStreamExt};
use graphql_client::{GraphQLQuery, Response};
use octocrab::Octocrab;
use octocrab::models::{CommentId, IssueState};
use octocrab::params::State;
use regex::Regex;
use tokio::pin;
use tokio::runtime::Runtime;

use gittask::{Comment, Label, Subtask, Task};
use crate::connectors::{RemoteConnector, RemoteTaskState};
use crate::util::color_str_to_rgb_str;

pub struct GithubRemoteConnector;

static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| {
    Runtime::new().unwrap()
});

static REMOTE_URL_REGEX: LazyLock<Regex> = LazyLock::new(|| {
    // Either a URL (`https://`, `http://` or `ssh://`, optionally with credentials, a `www.` or
    // `ssh.` host prefix and a port) or the scp-like `[user@]github.com:owner/repo` form.
    Regex::new(concat!(
        "(?i)^(?:",
        "(?:https?|ssh)://(?:[^@/\\s]+@)?(?:www\\.|ssh\\.)?github\\.com(?::\\d+)?/",
        "|(?:[^@/:\\s]+@)?github\\.com:",
        ")(?P<user>[a-zA-Z0-9._-]+)/(?P<repo>[a-zA-Z0-9._-]+?)(?:\\.git)?/?$",
    )).unwrap()
});

static CRAB: LazyLock<Arc<Octocrab>> = LazyLock::new(|| {
    match get_token_from_env() {
        Some(token) => Arc::new(Octocrab::builder().personal_token(token).build().unwrap()),
        None => octocrab::instance()
    }
});

impl RemoteConnector for GithubRemoteConnector {
    fn type_name(&self) -> &str {
        "github"
    }

    fn supports_remote(&self, url: &str) -> Option<(String, String)> {
        match REMOTE_URL_REGEX.captures(url) {
            Some(caps) if caps.len() >= 3 => {
                let user = caps.name("user")?.as_str().to_string();
                let repo = caps.name("repo")?.as_str().to_string();
                Some((user, repo))
            },
            _ => None,
        }
    }

    fn list_remote_tasks(
        &self,
        user: &String,
        repo: &String,
        with_comments: bool,
        with_labels: bool,
        _with_subtasks: bool,
        limit: Option<usize>,
        state: RemoteTaskState,
        task_statuses: &Vec<String>
    ) -> Result<Vec<Task>, String> {
        let state = match state {
            RemoteTaskState::Open(_, _) => State::Open,
            RemoteTaskState::Closed(_, _) => State::Closed,
            RemoteTaskState::All => State::All,
        };
        RUNTIME.block_on(
            list_issues(
                user,
                repo,
                with_comments,
                with_labels,
                limit,
                state,
                task_statuses
            ))
    }

    fn get_remote_task(
        &self,
        user: &String,
        repo: &String,
        task_id: &String,
        with_comments: bool,
        with_labels: bool,
        task_statuses: &Vec<String>
    ) -> Result<Option<Task>, String> {
        RUNTIME.block_on(
            get_issue(
                &user, &repo, task_id.parse().map_err(|_| format!("Invalid task ID: {task_id}"))?, with_comments, with_labels, task_statuses
            )
        )
    }

    fn create_remote_task(&self, user: &String, repo: &String, task: &Task) -> Result<String, String> {
        match get_token_from_env() {
            Some(_) => RUNTIME.block_on(create_issue(user, repo, task)),
            None => Err("Could not find GITHUB_TOKEN environment variable.".to_string())
        }
    }

    fn create_remote_comment(&self, user: &String, repo: &String, task_id: &String, comment: &Comment) -> Result<String, String> {
        match get_token_from_env() {
            Some(_) => RUNTIME.block_on(create_comment(user, repo, task_id, comment)),
            None => Err("Could not find GITHUB_TOKEN environment variable.".to_string())
        }
    }

    fn create_remote_label(&self, user: &String, repo: &String, task_id: &String, label: &Label) -> Result<(), String> {
        match get_token_from_env() {
            Some(_) => RUNTIME.block_on(
                add_label(
                    user,
                    repo,
                    task_id.parse().map_err(|_| format!("Invalid task ID: {task_id}"))?,
                    label
                )),
            None => Err("Could not find GITHUB_TOKEN environment variable.".to_string())
        }
    }

    fn update_remote_task(
        &self,
        user: &String,
        repo: &String,
        task: &Task,
        labels: Option<&Vec<Label>>,
        state: RemoteTaskState
    ) -> Result<(), String> {
        match get_token_from_env() {
            Some(_) => {
                let state = match state {
                    RemoteTaskState::Closed(_, _) => IssueState::Closed,
                    _ => IssueState::Open,
                };
                let task_id = task.get_id().ok_or_else(|| "Task has no ID".to_string())?;
                let empty_string = String::new();
                RUNTIME.block_on(
                    update_issue(
                        user,
                        repo,
                        task_id.parse().map_err(|_| format!("Invalid task ID: {task_id}"))?,
                        task.get_property("name").unwrap_or(&empty_string),
                        task.get_property("description").unwrap_or(&empty_string),
                        labels,
                        state
                    ))
            },
            None => Err("Could not find GITHUB_TOKEN environment variable.".to_string())
        }
    }

    fn update_remote_comment(&self, user: &String, repo: &String, _task_id: &String, comment_id: &String, text: &String) -> Result<(), String> {
        match get_token_from_env() {
            Some(_) => RUNTIME.block_on(update_comment(user, repo, comment_id.parse().map_err(|_| format!("Invalid comment ID: {comment_id}"))?, text)),
            None => Err("Could not find GITHUB_TOKEN environment variable.".to_string())
        }
    }

    fn delete_remote_task(&self, user: &String, repo: &String, task_id: &String) -> Result<(), String> {
        match get_token_from_env() {
            Some(token) => {
                let issue_id = RUNTIME.block_on(get_issue_id(user, repo, task_id.parse().map_err(|_| format!("Invalid task ID: {task_id}"))?));
                if issue_id.is_err() {
                    return Err("Could not match task ID with GitHub internal issue ID.".to_string());
                }
                let issue_id = issue_id?;
                let variables = delete_issue::Variables {
                    issue_id,
                };

                let client = reqwest::blocking::Client::builder()
                    .user_agent("git-task/".to_owned() + env!("CARGO_PKG_VERSION"))
                    .default_headers(
                        std::iter::once((
                            reqwest::header::AUTHORIZATION,
                            reqwest::header::HeaderValue::from_str(&format!("Bearer {}", token)).map_err(|e| e.to_string())?,
                        )).collect(),
                    )
                    .build().map_err(|e| e.to_string())?;

                let response_body: Response<delete_issue::ResponseData> = client
                    .post("https://api.github.com/graphql")
                    .json(&DeleteIssue::build_query(variables))
                    .send().map_err(|e| e.to_string())?
                    .json().map_err(|e| e.to_string())?;

                if let Some(errors) = response_body.errors {
                    if !errors.is_empty() {
                        return Err(errors.first().unwrap().message.clone());
                    }
                }

                let response_data: Option<delete_issue::ResponseData> = response_body.data;

                if response_data.is_none() {
                    return Err("Missing response data.".to_string());
                }

                match response_data {
                    Some(_) => Ok(()),
                    None => Err("Response data not found".to_string())
                }
            },
            None => Err("Could not find GITHUB_TOKEN environment variable.".to_string()),
        }
    }

    fn delete_remote_comment(&self, user: &String, repo: &String, _task_id: &String, comment_id: &String) -> Result<(), String> {
        match get_token_from_env() {
            Some(_) => RUNTIME.block_on(delete_comment(user, repo, comment_id.parse().map_err(|_| format!("Invalid comment ID: {comment_id}"))?)),
            None => Err("Could not find GITHUB_TOKEN environment variable.".to_string())
        }
    }

    fn delete_remote_label(&self, user: &String, repo: &String, task_id: &String, name: &String) -> Result<(), String> {
        match get_token_from_env() {
            Some(_) => RUNTIME.block_on(delete_label(user, repo, task_id.parse().map_err(|_| format!("Invalid task ID: {task_id}"))?, name)),
            None => Err("Could not find GITHUB_TOKEN environment variable.".to_string())
        }
    }

    fn supports_subtasks(&self) -> bool {
        true
    }

    fn label_names_are_case_sensitive(&self) -> bool {
        false
    }

    fn supports_statuses(&self) -> bool {
        false
    }

    fn list_remote_subtasks(&self, user: &String, repo: &String, task_id: &String, task_statuses: &Vec<String>) -> Result<Vec<Subtask>, String> {
        RUNTIME.block_on(list_sub_issues(user, repo, task_id.parse().map_err(|e: std::num::ParseIntError| e.to_string())?, task_statuses))
    }

    fn create_remote_subtask(&self, user: &String, repo: &String, task_id: &String, subtask: &Subtask, _is_done: bool) -> Result<String, String> {
        if get_token_from_env().is_none() {
            return Err("Could not find GITHUB_TOKEN environment variable.".to_string());
        }
        let parent_number: u64 = task_id.parse().map_err(|e: std::num::ParseIntError| e.to_string())?;

        let task = Task::from_properties(
            "0".to_string(),
            HashMap::from([
                ("name".to_string(), subtask.get_name().to_string()),
                ("status".to_string(), subtask.get_status().to_string()),
                ("description".to_string(), String::new()),
            ]),
        ).map_err(|e| e.to_string())?;

        let sub_number: u64 = RUNTIME.block_on(create_issue(user, repo, &task))?
            .parse().map_err(|e: std::num::ParseIntError| e.to_string())?;

        RUNTIME.block_on(add_sub_issue(user, repo, parent_number, sub_number))
            .map_err(|e| format!("Issue #{sub_number} was created but could not be linked to #{parent_number}: {e}"))?;

        Ok(sub_number.to_string())
    }

    fn update_remote_subtask(&self, user: &String, repo: &String, _task_id: &String, subtask: &Subtask, is_done: bool) -> Result<(), String> {
        if get_token_from_env().is_none() {
            return Err("Could not find GITHUB_TOKEN environment variable.".to_string());
        }
        let sub_number = subtask.get_id()
            .ok_or_else(|| "Subtask has no ID".to_string())?
            .parse().map_err(|e: std::num::ParseIntError| e.to_string())?;
        let state = if is_done { IssueState::Closed } else { IssueState::Open };
        RUNTIME.block_on(update_sub_issue(user, repo, sub_number, subtask.get_name(), state))
    }

    fn delete_remote_subtask(&self, user: &String, repo: &String, task_id: &String, subtask_id: &String) -> Result<(), String> {
        if get_token_from_env().is_none() {
            return Err("Could not find GITHUB_TOKEN environment variable.".to_string());
        }
        let parent_number = task_id.parse().map_err(|e: std::num::ParseIntError| e.to_string())?;
        let sub_number = subtask_id.parse().map_err(|e: std::num::ParseIntError| e.to_string())?;
        RUNTIME.block_on(remove_sub_issue(user, repo, parent_number, sub_number))
    }
}

#[derive(GraphQLQuery)]
#[graphql(
    schema_path = "resources/github/schema.graphql",
    query_path = "resources/github/delete_issue.graphql",
    response_derives = "Debug"
)]
struct DeleteIssue;

async fn list_issues(
    user: &String,
    repo: &String,
    with_comments: bool,
    with_labels: bool,
    limit: Option<usize>,
    state: State,
    task_statuses: &Vec<String>
) -> Result<Vec<Task>, String> {
    let mut result = vec![];
    let crab = get_octocrab_instance().await;
    let stream = crab.issues(user, repo)
        .list()
        .state(state)
        .per_page(100)
        .send()
        .await.map_err(|e| e.to_string())?
        .into_stream(&crab);
    pin!(stream);
    let mut count = 0;
    while let Some(issue) = stream.try_next().await.map_err(|e| e.to_string())? {
        if limit.is_some() && count >= limit.unwrap() {
            break;
        }
        if issue.pull_request.is_some() {
            continue;
        }
        count += 1;
        let mut props = HashMap::new();
        props.insert(String::from("name"), issue.title);
        props.insert(String::from("status"), if issue.state == IssueState::Open { task_statuses.first().unwrap().clone() } else { task_statuses.last().unwrap().clone() } );
        props.insert(String::from("description"), issue.body.unwrap_or(String::new()));
        props.insert(String::from("created"), issue.created_at.timestamp().to_string());
        props.insert(String::from("author"), issue.user.login);

        let mut task = Task::from_properties(issue.number.to_string(), props).unwrap();

        if with_comments {
            // The listing already says how many comments an issue has.
            let task_comments = if issue.comments == 0 { vec![] } else { list_issue_comments(&crab, &user, &repo, issue.number).await? };
            task.set_comments(task_comments);
        }

        if with_labels {
            if !issue.labels.is_empty() {
                let labels = issue.labels.iter()
                    .map(|l| Label::new(
                        l.name.clone(),
                        Some(l.color.clone()),
                        l.description.clone()
                    ))
                    .collect();
                task.set_labels(labels);
            }
        }

        result.push(task);
    }

    Ok(result)
}

async fn list_issue_comments(crab: &Octocrab, user: &String, repo: &String, n: u64) -> Result<Vec<Comment>, String> {
    let mut result = vec![];
    let stream = match crab.issues(user, repo)
        .list_comments(n)
        .per_page(100)
        .send()
        .await {
        Ok(page) => page.into_stream(crab),
        Err(e) => return Err(format!("Could not fetch comments for issue {n}: {e}")),
    };
    pin!(stream);
    loop {
        match stream.try_next().await {
            Ok(Some(comment)) => {
                let comment = Comment::new(comment.id.to_string(), HashMap::from([
                    ("author".to_string(), comment.user.login),
                    ("created".to_string(), comment.created_at.timestamp().to_string()),
                ]), comment.body.unwrap_or_default());
                result.push(comment);
            },
            Ok(None) => break,
            Err(e) => return Err(format!("Could not fetch comments for issue {n}: {e}")),
        }
    }

    Ok(result)
}

async fn get_issue(
    user: &String,
    repo: &String,
    n: u64,
    with_comments: bool,
    with_labels: bool,
    task_statuses: &Vec<String>
) -> Result<Option<Task>, String> {
    let crab = get_octocrab_instance().await;
    let issue = crab.issues(user, repo).get(n).await;
    match issue {
        // The issues API also serves pull requests, which are not tasks.
        Ok(issue) if issue.pull_request.is_some() => Ok(None),
        Ok(issue) => {
            let mut props = HashMap::new();
            props.insert(String::from("name"), issue.title);
            props.insert(String::from("status"), if issue.state == IssueState::Open { task_statuses.first().unwrap().clone() } else { task_statuses.last().unwrap().clone() } );
            props.insert(String::from("description"), issue.body.unwrap_or(String::new()));
            props.insert(String::from("created"), issue.created_at.timestamp().to_string());
            props.insert(String::from("author"), issue.user.login);

            let mut task = Task::from_properties(n.to_string(), props).unwrap();

            if with_comments {
                let task_comments = if issue.comments == 0 { vec![] } else { list_issue_comments(&crab, user, repo, issue.number).await? };
                task.set_comments(task_comments);
            }

            if with_labels {
                let labels = issue.labels.iter()
                    .map(|l| Label::new(
                        l.name.to_string(),
                        Some(l.color.to_string()),
                        l.description.clone()
                    )).collect();
                task.set_labels(labels);
            }

            Ok(Some(task))
        },
        Err(octocrab::Error::GitHub { source, .. }) if source.status_code.as_u16() == 404 => Ok(None),
        Err(e) => Err(e.to_string())
    }
}

async fn create_issue(user: &String, repo: &String, task: &Task) -> Result<String, String> {
    let crab = get_octocrab_instance().await;
    let crab_issues = crab.issues(user, repo);
    let name = task.get_property("name").ok_or_else(|| "Task has no name".to_string())?;
    let mut create_builder = crab_issues.create(name);
    if let Some(description) = task.get_property("description") {
        create_builder = create_builder.body(description);
    }
    if let Some(labels) = task.get_labels() {
        if !labels.is_empty() {
            prepare_labels(user, repo, labels, &crab).await;
            let labels = labels.iter().map(|l| l.get_name()).collect::<Vec<_>>();
            create_builder = create_builder.labels(labels);
        }
    }
    match create_builder.send().await {
        Ok(issue) => Ok(issue.number.to_string()),
        Err(e) => Err(e.to_string())
    }
}

async fn create_comment(user: &String, repo: &String, task_id: &String, comment: &Comment) -> Result<String, String> {
    let crab = get_octocrab_instance().await;
    match crab.issues(user, repo).create_comment(task_id.parse().map_err(|_| format!("Invalid task ID: {task_id}"))?, comment.get_text()).await {
        Ok(comment) => Ok(comment.id.to_string()),
        Err(e) => Err(e.to_string())
    }
}

async fn add_label(
    user: &String,
    repo: &String,
    n: u64,
    label: &Label,
) -> Result<(), String> {
    let crab = get_octocrab_instance().await;
    let _ = prepare_labels(user, repo, &vec![label.clone()], &crab).await;
    let add_label_body = vec![label.get_name()];
    crab
        .issues(user, repo)
        .add_labels(n, &add_label_body)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

async fn prepare_labels(
    user: &String,
    repo: &String,
    labels: &Vec<Label>,
    crab: &Arc<Octocrab>)
{
    let existing_labels_stream = match crab
        .issues(user, repo)
        .list_labels_for_repo()
        .per_page(100)
        .send()
        .await {
        Ok(page) => page.into_stream(&crab),
        Err(e) => {
            eprintln!("ERROR fetching labels: {e}");
            return;
        }
    };
    pin!(existing_labels_stream);
    let mut labels_to_create = labels.clone();
    while let Some(Ok(label)) = existing_labels_stream.next().await {
        if let Some(pos) = labels_to_create.iter().position(|l| l.get_name().to_lowercase() == label.name.to_lowercase()) {
            labels_to_create.remove(pos);
        }
    }
    for l in labels_to_create.iter() {
        if let Err(e) = crab
            .issues(user, repo)
            .create_label(
                l.get_name(),
                color_str_to_rgb_str(&l.get_color()),
                l.get_description().unwrap_or_else(|| "".to_string()),
            )
            .await {
            eprintln!("ERROR creating label {}: {e}", l.get_name());
        }
    }
}

async fn update_issue(user: &String, repo: &String, n: u64, title: &String, body: &String, labels: Option<&Vec<Label>>, state: IssueState) -> Result<(), String> {
    let crab = get_octocrab_instance().await;
    let crab_issues = crab.issues(user, repo);
    let mut update_builder = crab_issues.update(n).title(title).body(body).state(state);
    let label_list;
    if let Some(labels) = labels {
        if !labels.is_empty() {
            prepare_labels(user, repo, labels, &crab).await;
        }
        label_list = labels.iter().map(|l| l.get_name()).collect::<Vec<_>>();
        update_builder = update_builder.labels(&label_list);
    }
    match update_builder.send().await {
        Ok(_) => Ok(()),
        Err(e) => Err(e.to_string())
    }
}

async fn update_comment(user: &String, repo: &String, n: u64, text: &String) -> Result<(), String> {
    let crab = get_octocrab_instance().await;
    match crab.issues(user, repo).update_comment(CommentId(n), text).await {
        Ok(_) => Ok(()),
        Err(e) => Err(e.to_string())
    }
}

async fn delete_comment(user: &String, repo: &String, n: u64) -> Result<(), String> {
    let crab = get_octocrab_instance().await;
    match crab.issues(user, repo).delete_comment(CommentId(n)).await {
        Ok(_) => Ok(()),
        Err(e) => Err(e.to_string())
    }
}

pub async fn delete_label(
    user: &String,
    repo: &String,
    n: u64,
    label_name: &str,
) -> Result<(), String> {
    let crab = get_octocrab_instance().await;

    crab
        .issues(user, repo)
        .remove_label(n, label_name)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

async fn get_issue_id(user: &String, repo: &String, n: u64) -> Result<String, String> {
    let crab = get_octocrab_instance().await;
    let issue = crab.issues(user, repo).get(n).await;
    match issue {
        Ok(issue) => Ok(issue.node_id),
        Err(e) => Err(e.to_string()),
    }
}

async fn list_sub_issues(user: &String, repo: &String, n: u64, task_statuses: &Vec<String>) -> Result<Vec<Subtask>, String> {
    let crab = get_octocrab_instance().await;
    let per_page = 100;
    let mut issues: Vec<octocrab::models::issues::Issue> = vec![];
    for page in 1.. {
        let url = format!("/repos/{user}/{repo}/issues/{n}/sub_issues?per_page={per_page}&page={page}");
        let batch: Vec<octocrab::models::issues::Issue> = crab
            .get::<Vec<octocrab::models::issues::Issue>, _, ()>(url, None)
            .await
            .map_err(|e| e.to_string())?;
        let last_page = batch.len() < per_page;
        issues.extend(batch);
        if last_page {
            break;
        }
    }

    let empty_string = String::new();
    let open_status = task_statuses.first().unwrap_or(&empty_string);
    let closed_status = task_statuses.last().unwrap_or(&empty_string);

    Ok(issues.iter().map(|issue| {
        let status = if issue.state == IssueState::Open { open_status } else { closed_status };
        let mut props = HashMap::new();
        props.insert("created".to_string(), issue.created_at.timestamp().to_string());
        props.insert("author".to_string(), issue.user.login.clone());
        Subtask::new(Some(issue.number.to_string()), issue.title.clone(), status.clone(), props)
    }).collect())
}

// The sub-issue endpoints take the issue's global database id, not its per-repo number.
async fn get_issue_database_id(user: &String, repo: &String, n: u64) -> Result<octocrab::models::IssueId, String> {
    let crab = get_octocrab_instance().await;
    crab.issues(user, repo).get(n).await
        .map(|issue| issue.id)
        .map_err(|e| e.to_string())
}

async fn add_sub_issue(user: &String, repo: &String, parent: u64, sub: u64) -> Result<(), String> {
    let sub_id = get_issue_database_id(user, repo, sub).await?;
    let crab = get_octocrab_instance().await;
    let url = format!("/repos/{user}/{repo}/issues/{parent}/sub_issues");
    let body = serde_json::json!({ "sub_issue_id": sub_id });
    crab.post::<_, serde_json::Value>(url, Some(&body))
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

async fn remove_sub_issue(user: &String, repo: &String, parent: u64, sub: u64) -> Result<(), String> {
    let sub_id = get_issue_database_id(user, repo, sub).await?;
    let crab = get_octocrab_instance().await;
    let url = format!("/repos/{user}/{repo}/issues/{parent}/sub_issue");
    let body = serde_json::json!({ "sub_issue_id": sub_id });
    crab.delete::<serde_json::Value, _, _>(url, Some(&body))
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

async fn update_sub_issue(user: &String, repo: &String, n: u64, title: &str, state: IssueState) -> Result<(), String> {
    let crab = get_octocrab_instance().await;
    match crab.issues(user, repo).update(n).title(title).state(state).send().await {
        Ok(_) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

async fn get_octocrab_instance() -> Arc<Octocrab> {
    CRAB.clone()
}

fn get_token_from_env() -> Option<String> {
    std::env::var("GITHUB_TOKEN").or_else(|_| std::env::var("GITHUB_API_TOKEN")).ok()
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_list_issue_comments_reports_a_failed_fetch() {
        let result = RUNTIME.block_on(async {
            let crab = Octocrab::builder().base_uri("http://127.0.0.1:9").unwrap().build().unwrap();
            list_issue_comments(&crab, &"user".to_string(), &"repo".to_string(), 1).await
        });

        assert!(result.is_err(), "a failed comment fetch must not look like an issue without comments, got {} comments", result.as_ref().map(|c| c.len()).unwrap_or(0));
    }

    #[test]
    fn test_remote_url() {
        let connector = GithubRemoteConnector {};

        assert_eq!(connector.supports_remote("git@github.com:VIK-777/java-telegram-meetup-bot.git"), Some(("VIK-777".to_string(), "java-telegram-meetup-bot".to_string())));
        assert_eq!(connector.supports_remote("https://github.com/jhspetersson/fselect.git"), Some(("jhspetersson".to_string(), "fselect".to_string())));
        assert_eq!(connector.supports_remote("https://github.com/jhspetersson/fselect"), Some(("jhspetersson".to_string(), "fselect".to_string())));
    }

    #[test]
    fn test_remote_url_forms() {
        let connector = GithubRemoteConnector {};
        let expected = Some(("owner".to_string(), "repo".to_string()));

        for url in [
            "https://github.com/owner/repo",
            "https://github.com/owner/repo.git/",
            "https://user@github.com/owner/repo.git",
            "https://x-access-token:ghp_abc123@github.com/owner/repo.git",
            "https://GitHub.com/owner/repo.git",
            "https://www.github.com/owner/repo.git",
            "http://github.com/owner/repo.git",
            "git@github.com:owner/repo.git",
            "org-123@github.com:owner/repo.git",
            "github.com:owner/repo.git",
            "ssh://git@github.com/owner/repo.git",
            "ssh://git@github.com:22/owner/repo.git",
            "ssh://git@ssh.github.com:443/owner/repo.git",
        ] {
            assert_eq!(connector.supports_remote(url), expected, "{url}");
        }
    }

    #[test]
    fn test_remote_url_rejects_other_hosts() {
        let connector = GithubRemoteConnector {};

        for url in [
            "git@githubXcom:owner/repo.git",
            "https://notgithub.com/owner/repo.git",
            "https://github.com.example.org/owner/repo.git",
            "https://example.org/github.com/owner/repo.git",
            "git://github.com/owner/repo.git",
            "git@gitlab.com:owner/repo.git",
        ] {
            assert_eq!(connector.supports_remote(url), None, "{url}");
        }
    }

    #[test]
    fn test_remote_url_with_underscore() {
        let connector = GithubRemoteConnector {};
        assert_eq!(connector.supports_remote("https://github.com/some_user/my_repo.git"), Some(("some_user".to_string(), "my_repo".to_string())));
    }

    #[test]
    fn test_remote_url_repo_with_dot() {
        let connector = GithubRemoteConnector {};
        assert_eq!(connector.supports_remote("https://github.com/vercel/next.js.git"), Some(("vercel".to_string(), "next.js".to_string())));
        assert_eq!(connector.supports_remote("https://github.com/vercel/next.js"), Some(("vercel".to_string(), "next.js".to_string())));
    }

}