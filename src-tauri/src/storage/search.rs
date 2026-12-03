use super::*;

const MAX_RESULTS: usize = 40;
const MAX_PASSAGES_PER_DRAFT: usize = 6;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    id: Uuid,
    title: String,
    excerpt: Option<String>,
    line: Option<usize>,
    cursor: Option<Cursor>,
}

impl Store {
    pub fn search_paths(&self, project: Option<Uuid>) -> io::Result<Vec<(Uuid, PathBuf)>> {
        if let Some(id) = project {
            let project = self
                .projects()
                .into_iter()
                .find(|project| project.id == id)
                .ok_or_else(|| invalid("Project not found."))?;
            return Ok(project
                .chapters
                .into_iter()
                .map(|id| (id, self.document_dir(id, false)))
                .collect());
        }
        let mut paths = id_dirs(&self.collection(false))?;
        for project in self.projects() {
            paths.extend(
                project
                    .chapters
                    .into_iter()
                    .map(|id| (id, self.document_dir(id, false))),
            );
        }
        Ok(paths)
    }
}

pub fn search_manuscript(
    paths: Vec<(Uuid, PathBuf)>,
    query: &str,
    canceled: impl Fn() -> bool,
) -> io::Result<Vec<SearchHit>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    if query.chars().count() > 160 || query.chars().any(char::is_control) {
        return Err(invalid("Search for up to 160 characters on one line."));
    }
    let needle = folded(query);
    let mut results = Vec::new();
    let mut bodies = Vec::new();
    for (id, path) in paths {
        if canceled() {
            return Ok(Vec::new());
        }
        let metadata: Metadata = match read_json(&path.join("meta.json")) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if folded(&metadata.title).contains(&needle) && results.len() < MAX_RESULTS {
            results.push(SearchHit {
                id,
                title: metadata.title.clone(),
                excerpt: None,
                line: None,
                cursor: None,
            });
        }
        bodies.push((id, metadata.title, body_path(&path, metadata.format)));
    }
    for (id, title, body) in bodies {
        if results.len() == MAX_RESULTS {
            break;
        }
        if canceled() {
            return Ok(Vec::new());
        }
        let text = match read_text(&body) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        let mut offset = 0;
        let mut passages = 0;
        for (line_index, raw_line) in text.split_inclusive('\n').enumerate() {
            if canceled() {
                return Ok(Vec::new());
            }
            let line = raw_line.trim_end_matches(['\r', '\n']);
            if let Some((start, end)) = original_match(line, &needle) {
                let excerpt = excerpt(line, start, end);
                let start = offset + line[..start].encode_utf16().count();
                let end = offset + line[..end].encode_utf16().count();
                results.push(SearchHit {
                    id,
                    title: title.clone(),
                    excerpt: Some(excerpt),
                    line: Some(line_index + 1),
                    cursor: Some(Cursor {
                        start,
                        end,
                        ..Cursor::default()
                    }),
                });
                passages += 1;
                if passages == MAX_PASSAGES_PER_DRAFT || results.len() == MAX_RESULTS {
                    break;
                }
            }
            offset += raw_line.encode_utf16().count();
        }
    }
    Ok(results)
}

fn folded(text: &str) -> String {
    if text.is_ascii() {
        text.to_ascii_lowercase()
    } else {
        text.chars().flat_map(char::to_lowercase).collect()
    }
}

fn original_match(line: &str, needle: &str) -> Option<(usize, usize)> {
    let matched = folded(line).find(needle)?;
    let end = matched + needle.len();
    if line.is_ascii() {
        return Some((matched, end));
    }
    let mut folded_offset = 0;
    let mut start = None;
    for (index, character) in line.char_indices() {
        folded_offset += character.to_lowercase().map(char::len_utf8).sum::<usize>();
        if folded_offset > matched && start.is_none() {
            start = Some(index);
        }
        if folded_offset >= end {
            return start.map(|start| (start, index + character.len_utf8()));
        }
    }
    None
}

fn excerpt(line: &str, start: usize, end: usize) -> String {
    let before = line[..start]
        .char_indices()
        .rev()
        .nth(44)
        .map_or(0, |(index, _)| index);
    let after = line[end..]
        .char_indices()
        .nth(75)
        .map_or(line.len(), |(index, _)| end + index);
    format!(
        "{}{}{}",
        if before > 0 { "…" } else { "" },
        line[before..after].trim(),
        if after < line.len() { "…" } else { "" }
    )
}
