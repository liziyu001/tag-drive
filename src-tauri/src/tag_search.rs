use std::{iter::Peekable, str::Chars};

use serde::{Deserialize, Serialize};

use crate::catalog::Result;

#[derive(Default, Deserialize, Serialize)]
pub struct TagQuery {
    pub all: Vec<String>,
    pub any: Vec<String>,
    pub none: Vec<String>,
}

impl TagQuery {
    pub fn expression(&self) -> String {
        [('+', &self.all), ('|', &self.any), ('-', &self.none)]
            .into_iter()
            .flat_map(|(operator, tags)| {
                tags.iter()
                    .map(move |tag| format!("{operator}{}", tag_literal(tag)))
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn parse(expression: &str) -> Result<Self> {
        let mut input = expression.trim().chars().peekable();
        let mut query = Self::default();

        while let Some(&first) = input.peek() {
            let group = match first {
                '+' | '-' | '|' => {
                    input.next();
                    match first {
                        '+' => &mut query.all,
                        '-' => &mut query.none,
                        _ => &mut query.any,
                    }
                }
                _ => &mut query.all,
            };
            group.push(read_name(&mut input)?);

            let separated = input.next_if(|c| c.is_whitespace()).is_some();
            while input.next_if(|c| c.is_whitespace()).is_some() {}
            match input.peek() {
                None => break,
                Some(',') => {
                    input.next();
                    while input.next_if(|c| c.is_whitespace()).is_some() {}
                    if input.peek().is_none() {
                        return Err("Enter a tag after the comma.".into());
                    }
                }
                Some(_) if separated => (),
                Some(_) => return Err("Separate tag terms with a space or comma.".into()),
            }
        }

        Ok(query)
    }
}

pub(crate) fn tag_literal(name: &str) -> String {
    if name.starts_with(['+', '-', '|'])
        || name
            .chars()
            .any(|ch| ch.is_whitespace() || matches!(ch, ',' | '|' | '"' | '\\'))
    {
        let escaped = name.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    } else {
        name.to_owned()
    }
}

fn read_name(input: &mut Peekable<Chars<'_>>) -> Result<String> {
    let mut name = String::new();
    if input.next_if_eq(&'"').is_some() {
        loop {
            match input.next() {
                Some('"') => break,
                Some('\\') => match input.next() {
                    Some(c @ ('"' | '\\')) => name.push(c),
                    _ => {
                        return Err(
                            r#"Inside quotes, use \" for a quote or \\ for a backslash."#.into(),
                        );
                    }
                },
                Some(c) => name.push(c),
                None => return Err("Close the quoted tag name with a double quote.".into()),
            }
        }
    } else {
        if matches!(input.peek(), Some('+' | '-' | '|')) {
            return Err("Quote a tag name that starts with +, -, or |.".into());
        }
        while let Some(c) = input.next_if(|c| !c.is_whitespace() && *c != ',') {
            if matches!(c, '"' | '|') {
                return Err(
                    "Separate tag terms with a space or comma, or quote the whole tag name.".into(),
                );
            }
            name.push(c);
        }
    }

    if name.trim().is_empty() {
        return Err("Enter a tag name for each term.".into());
    }
    Ok(name)
}

#[cfg(test)]
mod tests {
    use crate::catalog::{Catalog, Scope};
    use std::fs;

    use super::TagQuery;

    #[test]
    fn tag_search_formats_graphical_groups_losslessly() {
        for expression in [
            r#"+film |rare |"修復 版" -duplicate"#,
            r#"+rare |rare |restored -"cut, \"B\"" +"\\archive" "-alt" "|tag""#,
            r#"+a -a, |"日本語", +"𠮷 珍藏""#,
            "",
        ] {
            let query = TagQuery::parse(expression).unwrap();
            let decoded = TagQuery::parse(&query.expression()).unwrap();
            assert_eq!(decoded.all, query.all);
            assert_eq!(decoded.any, query.any);
            assert_eq!(decoded.none, query.none);
        }
        assert_eq!(TagQuery::default().expression(), "");
    }

    #[test]
    fn tag_search_parses_groups_and_quoted_names() {
        let query =
            TagQuery::parse(r#"+映画, -duplicate |"收藏, 珍藏" |"cut \"B\"" "C:\\demo""#).unwrap();
        assert_eq!(query.all, ["映画", r"C:\demo"]);
        assert_eq!(query.none, ["duplicate"]);
        assert_eq!(query.any, ["收藏, 珍藏", "cut \"B\""]);
        assert_eq!(
            TagQuery::parse("+aaa,-bbb,+eee").unwrap().all,
            ["aaa", "eee"]
        );
        assert_eq!(TagQuery::parse(r#""+bonus""#).unwrap().all, ["+bonus"]);
        assert!(TagQuery::parse(" \t ").unwrap().all.is_empty());
    }

    #[test]
    fn tag_search_rejects_incomplete_or_ambiguous_input() {
        for text in [
            "+",
            "+ foo",
            "|,x",
            "x,",
            ",x",
            "x,,y",
            "x|y",
            "+-x",
            "x\"y\"",
            "\"a\"b",
            "\"\"",
            "\"hello",
            r#""bad\q""#,
        ] {
            assert!(TagQuery::parse(text).is_err(), "accepted {text:?}");
        }
    }

    #[test]
    fn tag_search_matches_only_tracked_items_within_the_open_tree() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().join("archive");
        let scope_path = root.join("日本映画");
        let sibling = root.join("日本映画-old");
        let tagged_folder = scope_path.join("修復版");
        fs::create_dir_all(&tagged_folder).unwrap();
        fs::create_dir_all(&sibling).unwrap();
        let qualified = tagged_folder.join("Film 珍藏.mkv");
        let duplicate = scope_path.join("duplicate.mkv");
        let wrong_case = scope_path.join("wrong-case.mkv");
        let untagged = scope_path.join("tracked.txt");
        let unknown = scope_path.join("untracked.txt");
        let outside = sibling.join("Film 珍藏.mkv");
        for path in [
            &qualified,
            &duplicate,
            &wrong_case,
            &untagged,
            &unknown,
            &outside,
        ] {
            fs::write(path, b"fixture").unwrap();
        }

        let mut catalog = Catalog::open(&fixture.path().join("catalog.sqlite3")).unwrap();
        let outer = Scope::open(&root).unwrap();
        let scope = Scope::open(&scope_path).unwrap();
        let literal = "收藏, '珍藏'";
        for path in [&tagged_folder, &qualified, &duplicate, &outside, &root] {
            let item = outer.item(path).unwrap();
            catalog.edit_tag(&item, "film", true).unwrap();
            catalog.edit_tag(&item, literal, true).unwrap();
        }
        catalog
            .edit_tag(&outer.item(&duplicate).unwrap(), "duplicate", true)
            .unwrap();
        let wrong_case = outer.item(&wrong_case).unwrap();
        catalog.edit_tag(&wrong_case, "Film", true).unwrap();
        catalog.edit_tag(&wrong_case, literal, true).unwrap();
        catalog.track(&outer.item(&untagged).unwrap()).unwrap();

        let query = TagQuery::parse(r#"+film |"收藏, '珍藏'" |写真 -duplicate"#).unwrap();
        let matches = catalog.search(&scope, &query).unwrap();
        assert_eq!(matches.len(), 2);
        assert!(
            matches
                .iter()
                .any(|(_, item)| item.folder && item.path == tagged_folder.canonicalize().unwrap())
        );
        assert!(
            matches
                .iter()
                .any(|(_, item)| !item.folder && item.path == qualified.canonicalize().unwrap())
        );
        assert_ne!(matches[0].0, matches[1].0);

        let negative = catalog
            .search(&scope, &TagQuery::parse("-film").unwrap())
            .unwrap();
        assert_eq!(negative.len(), 2);
        assert!(
            negative
                .iter()
                .any(|(_, item)| item.path == untagged.canonicalize().unwrap())
        );
        assert_eq!(
            catalog
                .search(&scope, &TagQuery::parse("").unwrap())
                .unwrap()
                .len(),
            5
        );
        assert!(
            catalog
                .search(&scope, &TagQuery::parse("|unknown").unwrap())
                .unwrap()
                .is_empty()
        );
        assert_eq!(catalog.search(&outer, &query).unwrap().len(), 4);
    }
}
