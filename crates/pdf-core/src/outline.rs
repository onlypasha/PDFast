use crate::Document;
use hayro::hayro_syntax::object::{self, Array, Dict, Object, ObjectIdentifier};
use std::collections::{HashMap, HashSet};

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Bookmark {
    pub title: String,
    pub page: Option<usize>,
    pub depth: usize,
}

fn title(raw: &[u8]) -> String {
    let bytes = &raw[..raw.len().min(2048)];
    if let Some(utf16) = bytes.strip_prefix(&[0xfe, 0xff]) {
        String::from_utf16_lossy(
            &utf16
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect::<Vec<_>>(),
        )
    } else {
        let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .unwrap_or_else(|_| bytes.iter().copied().map(char::from).collect())
    }
}

fn destination(obj: Object<'_>, pages: &HashMap<ObjectIdentifier, usize>) -> Option<usize> {
    let a = match obj {
        Object::Array(a) => a,
        Object::Dict(d) => d.get::<Array<'_>>(b"D")?,
        _ => return None,
    };
    let id = a.raw_iter().next()?.as_obj_ref()?;
    pages.get(&id.into()).copied()
}

impl Document {
    pub fn outline(&self) -> Vec<Bookmark> {
        let xref = self.pdf.xref();
        let Some(root) = xref.get::<Dict<'_>>(xref.root_id()) else {
            return vec![];
        };
        let Some(first) = root
            .get::<Dict<'_>>(b"Outlines")
            .and_then(|d| d.get::<Dict<'_>>(b"First"))
        else {
            return vec![];
        };
        let pages: HashMap<_, _> = self
            .pdf
            .pages()
            .iter()
            .enumerate()
            .filter_map(|(n, p)| Some((p.raw().obj_id()?, n)))
            .collect();
        let mut names = HashMap::new();
        if let Some(dict) = root.get::<Dict<'_>>(b"Dests") {
            for key in dict.keys().take(8192) {
                if let Some(n) = dict
                    .get::<Object<'_>>(&key)
                    .and_then(|v| destination(v, &pages))
                    && key.as_ref().len() <= 256
                {
                    names.insert(key.as_ref().to_vec(), n);
                }
            }
        }
        // Resolve local named destinations without following external actions.
        if let Some(tree) = root
            .get::<Dict<'_>>(b"Names")
            .and_then(|d| d.get::<Dict<'_>>(b"Dests"))
        {
            let mut stack = vec![tree];
            let mut visited = HashSet::new();
            while let Some(node) = stack.pop() {
                if node.obj_id().is_some_and(|id| !visited.insert(id)) {
                    continue;
                }
                if visited.len() > 4096 || names.len() >= 8192 {
                    break;
                }
                if let Some(kids) = node.get::<Array<'_>>(b"Kids") {
                    stack.extend(
                        kids.filter_iter::<Dict<'_>>()
                            .take(4096usize.saturating_sub(stack.len())),
                    );
                }
                if let Some(array) = node.get::<Array<'_>>(b"Names") {
                    let mut pairs = array.flex_iter();
                    for _ in 0..8192usize.saturating_sub(names.len()) {
                        let Some(key) = pairs.next::<object::String<'_>>() else {
                            break;
                        };
                        if let Some(n) = pairs
                            .next::<Object<'_>>()
                            .and_then(|d| destination(d, &pages))
                            && key.as_bytes().len() <= 256
                        {
                            names.insert(key.as_bytes().to_vec(), n);
                        }
                    }
                }
            }
        }
        let mut result = Vec::new();
        let mut remaining = 512 * 1024usize;
        let mut stack = vec![(first, 0)];
        let mut seen = HashSet::new();
        while let Some((item, depth)) = stack.pop() {
            if result.len() >= 4096 {
                break;
            }
            if item.obj_id().is_some_and(|id| !seen.insert(id)) {
                continue;
            }
            let target = item.get::<Object<'_>>(b"Dest").or_else(|| {
                let action = item.get::<Dict<'_>>(b"A")?;
                if action.get::<object::Name<'_>>(b"S")?.as_str() != "GoTo" {
                    return None;
                }
                action.get::<Object<'_>>(b"D")
            });
            let page = target.and_then(|obj| match obj {
                Object::String(s) => names.get(s.as_bytes()).copied(),
                Object::Name(n) => names.get(n.as_ref()).copied(),
                value => destination(value, &pages),
            });
            let title = item
                .get::<object::String<'_>>(b"Title")
                .map(|s| title(&s))
                .unwrap_or_else(|| "Untitled".into());
            if title.len() > remaining {
                break;
            }
            remaining -= title.len();
            result.push(Bookmark { title, page, depth });
            if let Some(next) = item.get::<Dict<'_>>(b"Next") {
                stack.push((next, depth));
            }
            if depth < 32
                && let Some(child) = item.get::<Dict<'_>>(b"First")
            {
                stack.push((child, depth + 1));
            }
        }
        result
    }
}
