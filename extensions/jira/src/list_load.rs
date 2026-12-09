//! Loading the issue list: search pages, board sprints and the search/filter events.

use crate::app::App;
use crate::client::{Answer, status_text};
use crate::endpoints::{ISSUE_FIELDS, Request, Search, SprintIssues, SprintState};
use crate::jql::{self, Filter};
use crate::model::{SearchPage, SprintIssuesPage, SprintList};
use crate::state::{Cursor, Page, Sprint, View};

pub struct PageRequest<'a> {
    pub filter: Filter,
    pub query: &'a str,
    pub cursor: Option<&'a Cursor>,
    pub sprint: Option<&'a Sprint>,
}

impl App {
    pub(crate) fn reload_list(&mut self, filter: Filter, query: String) -> Result<(), String> {
        let request = PageRequest {
            filter,
            query: &query,
            cursor: None,
            sprint: None,
        };
        let page = self.fetch_page(&request)?;
        self.list.apply(filter, query, page);
        self.view = View::List;
        Ok(())
    }

    pub(crate) fn load_more(&mut self) -> Result<(), String> {
        let Some(cursor) = self.list.next.clone() else {
            return Ok(());
        };
        let request = PageRequest {
            filter: self.list.filter,
            query: &self.list.query,
            cursor: Some(&cursor),
            sprint: self.list.sprint.as_ref(),
        };
        let page = self.fetch_page(&request)?;
        self.list.append(page);
        Ok(())
    }

    fn fetch_page(&self, request: &PageRequest) -> Result<Page, String> {
        let board = self.settings.board;
        match (request.filter, board) {
            (Filter::Sprint, Some(board)) => self.fetch_sprint_page(request, board),
            _ => self.fetch_search_page(request),
        }
    }

    fn fetch_search_page(&self, request: &PageRequest) -> Result<Page, String> {
        let base = self.settings.base()?;
        let query = jql::build(request.filter, &self.settings.sources(), request.query);
        let token = match request.cursor {
            Some(Cursor::Token(token)) => Some(token.as_str()),
            _ => None,
        };
        let search = Search {
            jql: &query,
            fields: ISSUE_FIELDS,
            max_results: self.settings.max_results,
            page_token: token,
        };
        let page: SearchPage = self.client.json("search", base, &Request::Search(search))?;
        let more = page.is_last != Some(true);
        Ok(Page {
            issues: page.issues,
            next: page.next_page_token.filter(|_| more).map(Cursor::Token),
            sprint: None,
            notice: None,
        })
    }

    fn fetch_sprint_page(&self, request: &PageRequest, board: u64) -> Result<Page, String> {
        if matches!(request.cursor, Some(Cursor::Token(_))) {
            return self.fetch_search_page(request);
        }
        let sprint = match request.sprint {
            Some(sprint) => sprint.clone(),
            None => match self.find_sprint(board)? {
                Lookup::Found(sprint) => sprint,
                Lookup::NoSprints => return self.fallback_page(request),
            },
        };
        let base = self.settings.base()?;
        let query = jql::build_in_sprint(request.query);
        let start_at = match request.cursor {
            Some(Cursor::Offset(offset)) => Some(*offset),
            _ => None,
        };
        let sprint_issues = SprintIssues {
            jql: &query,
            max_results: self.settings.max_results,
            start_at,
        };
        let request_url = Request::SprintIssues {
            sprint: sprint.id,
            query: sprint_issues,
        };
        let page: SprintIssuesPage = self.client.json("sprint issues", base, &request_url)?;
        let first = page.start_at.or(start_at).unwrap_or(0);
        let next_offset = first.saturating_add(len_u32(page.issues.len()));
        let more = page.total.is_some_and(|total| next_offset < total) && !page.issues.is_empty();
        Ok(Page {
            issues: page.issues,
            next: more.then_some(Cursor::Offset(next_offset)),
            sprint: Some(sprint),
            notice: None,
        })
    }

    /// A board without sprints (kanban answers 400): use the `openSprints()` JQL and say so.
    fn fallback_page(&self, request: &PageRequest) -> Result<Page, String> {
        let mut page = self.fetch_search_page(request)?;
        page.notice = Some(NO_SPRINTS_NOTICE.to_owned());
        Ok(page)
    }

    /// The first active sprint of the board, else the first future one.
    fn find_sprint(&self, board: u64) -> Result<Lookup, String> {
        let base = self.settings.base()?;
        for state in [SprintState::Active, SprintState::Future] {
            let request = Request::BoardSprints { board, state };
            let answer: Answer<SprintList> = self.client.answer("board sprints", base, &request)?;
            let list = match answer {
                Ok(list) => list,
                Err(400) => return Ok(Lookup::NoSprints),
                Err(status) => return Err(format!("board sprints: {}", status_text(status))),
            };
            if let Some(entry) = list.values.into_iter().next() {
                let name = entry.name.unwrap_or_else(|| format!("Sprint {}", entry.id));
                return Ok(Lookup::Found(Sprint { id: entry.id, name }));
            }
        }
        Ok(Lookup::NoSprints)
    }
}

enum Lookup {
    Found(Sprint),
    NoSprints,
}

const NO_SPRINTS_NOTICE: &str = "Quadro sem sprints: usando openSprints()";

fn len_u32(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}
