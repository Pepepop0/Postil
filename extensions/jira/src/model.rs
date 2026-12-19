//! The slices of Jira's JSON this extension reads. Every field is optional on purpose.

use serde::Deserialize;
use serde_json::Value;

#[derive(Debug, Deserialize)]
pub struct Myself {
    #[serde(rename = "accountId")]
    pub account_id: String,
    #[serde(rename = "displayName")]
    pub display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SearchPage {
    #[serde(default)]
    pub issues: Vec<Issue>,
    #[serde(rename = "nextPageToken")]
    pub next_page_token: Option<String>,
    #[serde(rename = "isLast")]
    pub is_last: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct SprintIssuesPage {
    #[serde(default)]
    pub issues: Vec<Issue>,
    #[serde(rename = "startAt")]
    pub start_at: Option<u32>,
    pub total: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct SprintList {
    #[serde(default)]
    pub values: Vec<SprintEntry>,
}

#[derive(Debug, Deserialize)]
pub struct SprintEntry {
    pub id: u64,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Issue {
    pub key: String,
    #[serde(default)]
    pub fields: Fields,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Fields {
    pub summary: Option<String>,
    pub status: Option<Status>,
    pub issuetype: Option<Named>,
    pub priority: Option<Named>,
    pub updated: Option<String>,
    pub created: Option<String>,
    pub assignee: Option<Person>,
    pub reporter: Option<Person>,
    #[serde(default)]
    pub labels: Vec<String>,
    pub description: Option<Value>,
    pub timespent: Option<u64>,
    pub timeoriginalestimate: Option<u64>,
    pub timeestimate: Option<u64>,
    pub project: Option<Project>,
    pub parent: Option<Parent>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Status {
    pub name: Option<String>,
    #[serde(rename = "statusCategory")]
    pub category: Option<Category>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Category {
    pub key: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Named {
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Project {
    pub key: Option<String>,
    pub name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Parent {
    pub key: Option<String>,
    pub fields: Option<ParentFields>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ParentFields {
    pub summary: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Person {
    #[serde(rename = "displayName")]
    pub display_name: Option<String>,
    #[serde(rename = "accountId")]
    pub account_id: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Comments {
    #[serde(default)]
    pub comments: Vec<Comment>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Comment {
    pub author: Option<Person>,
    pub body: Option<Value>,
    pub created: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Worklogs {
    #[serde(default)]
    pub worklogs: Vec<Worklog>,
    pub total: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Worklog {
    pub id: Option<String>,
    pub author: Option<Person>,
    #[serde(rename = "timeSpentSeconds")]
    pub seconds: Option<u64>,
    pub started: Option<String>,
}

impl Person {
    pub fn name(&self) -> &str {
        self.display_name.as_deref().unwrap_or("?")
    }
}
