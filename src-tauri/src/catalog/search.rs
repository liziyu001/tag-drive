use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs::{self, File},
    path::{Path, PathBuf},
};

use super::{
    Catalog, Item, Result, Scope, ScopedTag, SearchTotals, error, is_link, path_from_key, path_key,
    valid_source,
};
use crate::tag_search::{TagQuery, tag_literal};
use rusqlite::params;

type TagSources = HashMap<PathBuf, HashSet<String>>;

impl Catalog {
    pub fn scoped_tag_list(&mut self, scope: &Scope) -> Result<Vec<ScopedTag>> {
        self.reconcile(scope)?;
        let sources = self.tag_sources(scope, None)?;
        let mut names = BTreeSet::new();
        let mut known_files = None;
        for (path, tags) in sources {
            let inside = path.starts_with(scope.path());
            let visible = if inside && path.is_file() {
                File::open(&path).is_ok()
            } else {
                let branch = if inside { &path } else { scope.path() };
                if fs::read_dir(branch).is_ok() {
                    true
                } else {
                    if known_files.is_none() {
                        known_files = Some(self.known_files(scope.path())?);
                    }
                    known_files.iter().flatten().any(|file| {
                        file.starts_with(branch) && supported_path(file) && is_readable_file(file)
                    })
                }
            };
            if visible {
                names.extend(tags);
            }
        }
        Ok(names
            .into_iter()
            .map(|name| ScopedTag {
                literal: tag_literal(&name),
                name,
            })
            .collect())
    }

    pub fn search(&self, scope: &Scope, query: &TagQuery) -> Result<Vec<Item>> {
        let mut matches = Vec::new();
        self.visit_matches(scope, query, |item| matches.push(item))?;
        Ok(matches)
    }

    pub(super) fn count_matches(&self, scope: &Scope, query: &TagQuery) -> Result<SearchTotals> {
        let mut totals = SearchTotals::default();
        self.visit_matches(scope, query, |item| {
            if item.folder {
                totals.folders += 1;
            } else {
                totals.files += 1;
            }
        })?;
        Ok(totals)
    }

    fn visit_matches(
        &self,
        scope: &Scope,
        query: &TagQuery,
        mut visit: impl FnMut(Item),
    ) -> Result<()> {
        let terms = serde_json::to_string(
            &query
                .all
                .iter()
                .chain(&query.any)
                .chain(&query.none)
                .collect::<HashSet<_>>(),
        )
        .map_err(error)?;
        let tags = self.tag_sources(scope, Some(&terms))?;
        for root in candidate_roots(scope, query, &tags) {
            if !supported_path(&root) || excluded(&tags, query, &root) {
                continue;
            }
            let mut known = self.known_files(&root)?;
            let mut pending = vec![root];
            while let Some(path) = pending.pop() {
                if excluded(&tags, query, &path) {
                    continue;
                }
                let Ok(metadata) = fs::symlink_metadata(&path) else {
                    continue;
                };
                if is_link(&metadata) {
                    continue;
                }
                if metadata.is_dir() {
                    let Ok(children) = fs::read_dir(&path) else {
                        continue;
                    };
                    pending.extend(
                        children
                            .filter_map(|entry| entry.ok())
                            .map(|entry| entry.path()),
                    );
                    if matches_positive(&tags, query, &path) {
                        visit(Item {
                            path,
                            folder: true,
                            known_identity: None,
                        });
                    }
                } else if metadata.is_file() {
                    known.remove(&path);
                    if matches_positive(&tags, query, &path) && File::open(&path).is_ok() {
                        visit(Item {
                            path,
                            folder: false,
                            known_identity: None,
                        });
                    }
                }
            }
            // A known file can be openable by its full path even when listing its parent fails.
            for path in known {
                if !excluded(&tags, query, &path)
                    && matches_positive(&tags, query, &path)
                    && supported_path(&path)
                    && is_readable_file(&path)
                {
                    visit(Item {
                        path,
                        folder: false,
                        known_identity: None,
                    });
                }
            }
        }
        Ok(())
    }

    fn known_files(&self, root: &Path) -> Result<HashSet<PathBuf>> {
        let scope = Scope(root.to_owned());
        let mut statement = self.0.prepare_cached(
            "SELECT path FROM items WHERE NOT is_folder AND (path = ?1 OR (path >= ?2 AND path < ?3))",
        ).map_err(error)?;
        statement
            .query_map(scope.bounds(), |row| row.get(0))
            .map_err(error)?
            .map(|row| path_from_key(row.map_err(error)?))
            .collect()
    }

    fn tag_sources(&self, scope: &Scope, terms: Option<&str>) -> Result<TagSources> {
        let [root, prefix, limit] = scope.bounds();
        let mut tags = TagSources::new();
        let mut seen = HashSet::new();
        if let Some(terms) = terms {
            let mut statement = self
                .0
                .prepare_cached(
                    "SELECT i.path, i.is_folder, i.identity, t.name
                 FROM json_each(?4) term
                 CROSS JOIN tags t ON t.name = term.value
                 CROSS JOIN item_tags a ON a.tag_id = t.id
                 CROSS JOIN items i ON i.id = a.item_id
                 WHERE i.path = ?1 OR (i.path >= ?2 AND i.path < ?3)",
                )
                .map_err(error)?;
            collect_sources(
                statement
                    .query(params![root, prefix, limit, terms])
                    .map_err(error)?,
                &mut tags,
                &mut seen,
            )?;
        } else {
            let mut statement = self
                .0
                .prepare_cached(
                    "SELECT i.path, i.is_folder, i.identity, t.name
                 FROM items i JOIN item_tags a ON a.item_id = i.id JOIN tags t ON t.id = a.tag_id
                 WHERE i.path = ?1 OR (i.path >= ?2 AND i.path < ?3)",
                )
                .map_err(error)?;
            collect_sources(
                statement
                    .query(params![root, prefix, limit])
                    .map_err(error)?,
                &mut tags,
                &mut seen,
            )?;
        }
        let mut statement = self
            .0
            .prepare_cached(
                "SELECT i.path, i.is_folder, i.identity, t.name
             FROM items i JOIN item_tags a ON a.item_id = i.id JOIN tags t ON t.id = a.tag_id
             WHERE i.path = ?1 AND i.is_folder
               AND (?2 IS NULL OR t.name IN (SELECT value FROM json_each(?2)))",
            )
            .map_err(error)?;
        for ancestor in scope
            .path()
            .ancestors()
            .skip(1)
            .filter(|path| path.is_absolute())
        {
            collect_sources(
                statement
                    .query(params![path_key(ancestor), terms])
                    .map_err(error)?,
                &mut tags,
                &mut seen,
            )?;
        }
        Ok(tags)
    }
}

fn collect_sources(
    mut rows: rusqlite::Rows<'_>,
    tags: &mut TagSources,
    seen: &mut HashSet<PathBuf>,
) -> Result<()> {
    while let Some(row) = rows.next().map_err(error)? {
        let path = path_from_key(row.get(0).map_err(error)?)?;
        if seen.insert(path.clone()) {
            let folder: bool = row.get(1).map_err(error)?;
            let identity: Option<Vec<u8>> = row.get(2).map_err(error)?;
            if supported_path(&path) && valid_source(&path, folder, identity.as_deref()) {
                tags.insert(path.clone(), HashSet::new());
            }
        }
        if let Some(assigned) = tags.get_mut(&path) {
            assigned.insert(row.get(3).map_err(error)?);
        }
    }
    Ok(())
}

fn candidate_roots(scope: &Scope, query: &TagQuery, tags: &TagSources) -> Vec<PathBuf> {
    if query.all.is_empty() && query.any.is_empty() {
        return vec![scope.path().to_owned()];
    }
    let required = query.all.iter().min_by_key(|name| {
        tags.values()
            .filter(|assigned| assigned.contains(*name))
            .count()
    });
    let candidates: HashSet<_> = tags
        .iter()
        .filter(|(_, assigned)| {
            required.map_or_else(
                || query.any.iter().any(|name| assigned.contains(name)),
                |name| assigned.contains(name),
            )
        })
        .map(|(path, _)| {
            if path.starts_with(scope.path()) {
                path.as_path()
            } else {
                scope.path()
            }
        })
        .collect();
    candidates
        .iter()
        .filter(|path| {
            !path
                .ancestors()
                .skip(1)
                .any(|parent| candidates.contains(parent))
        })
        .map(|path| path.to_path_buf())
        .collect()
}

fn has(tags: &TagSources, path: &Path, name: &str) -> bool {
    path.ancestors().any(|ancestor| {
        tags.get(ancestor)
            .is_some_and(|assigned| assigned.contains(name))
    })
}

fn excluded(tags: &TagSources, query: &TagQuery, path: &Path) -> bool {
    query.none.iter().any(|name| has(tags, path, name))
}

fn matches_positive(tags: &TagSources, query: &TagQuery, path: &Path) -> bool {
    query.all.iter().all(|name| has(tags, path, name))
        && (query.any.is_empty() || query.any.iter().any(|name| has(tags, path, name)))
}

fn supported_path(path: &Path) -> bool {
    path.ancestors()
        .filter(|part| part.is_absolute())
        .all(|part| crate::archive_picker::check_path(part).is_ok())
}

fn is_readable_file(path: &Path) -> bool {
    valid_source(path, false, None) && File::open(path).is_ok()
}
