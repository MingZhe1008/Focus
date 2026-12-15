//! Compile once per edit. A space means AND, a vertical bar separates alternatives.
use crate::index::{Bucket, ItemRef};
use regex::{Regex, RegexBuilder};
use serde::Deserialize;
use std::cmp::Ordering;
use std::collections::HashSet;

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub struct Query {
    pub id: u64,
    pub text: String,
    pub mode: String,
    pub drive: String,
    pub path: bool,
    pub case: bool,
    pub regex: bool,
    pub pinyin: bool,
    pub sort: String,
    pub desc: bool,
    pub stars: HashSet<String>,
    pub exclude: Exclusions,
}

/// Persistent result filters are separate from search syntax: they also
/// apply to empty queries, OR alternatives and regular expressions.
#[derive(Debug, Default, Clone, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Exclusions {
    pub suffixes: Vec<String>,
    pub folders: bool,
}

impl Exclusions {
    pub fn matches_name(&self, name: &str) -> bool {
        self.suffixes.iter().any(|suffix| {
            if suffix.len() < 2 || !suffix.starts_with('.') {
                return false;
            }
            if suffix.is_ascii() {
                name.len() >= suffix.len()
                    && name.as_bytes()[name.len() - suffix.len()..]
                        .eq_ignore_ascii_case(suffix.as_bytes())
            } else {
                name.to_lowercase().ends_with(&suffix.to_lowercase())
            }
        })
    }
    pub fn hides_dir(&self, path: &str) -> bool {
        self.folders
            && !self.suffixes.is_empty()
            && path.split('\\').any(|part| self.matches_name(part))
    }
    pub fn hides_item(&self, item: &ItemRef<'_>) -> bool {
        (self.folders || !item.folder) && self.matches_name(item.name)
    }
}

enum Rule {
    Name(Regex, bool, bool),
    Ascii(String, bool, bool),
    Ext(Vec<String>),
    Folder(bool),
    Size(Ordering, u64, bool),
}
struct Term {
    not: bool,
    rule: Rule,
}

pub struct Matcher {
    groups: Vec<Vec<Term>>,
}

fn pattern(s: &str, sensitive: bool) -> Result<Regex, String> {
    RegexBuilder::new(s)
        .case_insensitive(!sensitive)
        .size_limit(2 << 20)
        .build()
        .map_err(|e| format!("正则表达式无效\n{e}"))
}
fn bytes(s: &str) -> Result<Rule, String> {
    let cmp = match s.as_bytes().first() {
        Some(b'>') => Ordering::Greater,
        Some(b'<') => Ordering::Less,
        _ => Ordering::Equal,
    };
    let inclusive = s.starts_with(">=") || s.starts_with("<=");
    let v = s.trim_start_matches(['>', '<', '=']);
    let n = v
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(v.len());
    let unit = match &v[n..] {
        "" | "b" => 1u64,
        "k" | "kb" => 1 << 10,
        "m" | "mb" => 1 << 20,
        "g" | "gb" => 1 << 30,
        "t" | "tb" => 1 << 40,
        _ => return Err("未知单位，请使用 KB、MB、GB 或 TB".into()),
    };
    let num = v[..n]
        .parse::<f64>()
        .map_err(|_| "请输入文件大小，例如 size:>10mb")?;
    Ok(Rule::Size(cmp, (num * unit as f64) as u64, inclusive))
}
fn term(raw: &str, q: &Query) -> Result<Term, String> {
    let not = raw.starts_with('!');
    let s = raw.strip_prefix('!').unwrap_or(raw);
    let lower = s.to_lowercase();
    let rule = if let Some(v) = lower.strip_prefix("ext:") {
        Rule::Ext(
            v.split([';', ','])
                .map(|s| s.trim_start_matches('.').to_string())
                .collect(),
        )
    } else if lower == "file:" || lower == "folder:" || lower == "dir:" {
        Rule::Folder(lower != "file:")
    } else if let Some(v) = lower.strip_prefix("size:") {
        bytes(v)?
    } else if lower.starts_with("regex:") {
        Rule::Name(pattern(&s[6..], q.case)?, q.path, false)
    } else {
        let (s, path) = if lower.starts_with("path:") {
            (&s[5..], true)
        } else {
            (
                s,
                q.path || s.contains(['\\', '/']) || s.as_bytes().get(1) == Some(&b':'),
            )
        };
        let s = s.replace('/', "\\");
        let glob = s.contains(['*', '?']);
        let mut re = regex::escape(&s);
        if glob {
            re = format!("^{}$", re.replace("\\*", ".*").replace("\\?", "."));
        }
        let py = q.pinyin && !q.case && s.len() >= 2 && s.bytes().all(|b| b.is_ascii_alphabetic());
        if !glob && !q.case && s.is_ascii() && !s.is_empty() {
            Rule::Ascii(s.to_ascii_lowercase(), path, py)
        } else {
            Rule::Name(pattern(&re, q.case)?, path, py)
        }
    };
    Ok(Term { not, rule })
}
impl Matcher {
    pub fn compile(q: &Query) -> Result<Self, String> {
        if q.regex {
            return Ok(Self {
                groups: vec![vec![Term {
                    not: false,
                    rule: Rule::Name(pattern(&q.text, q.case)?, q.path, false),
                }]],
            });
        }
        let mut groups = Vec::new();
        let mut g = Vec::new();
        let mut buf = String::new();
        let mut quote = false;
        for c in q.text.chars().chain([' ']) {
            if c == '"' {
                quote = !quote;
                continue;
            }
            if !quote && (c.is_whitespace() || c == '|') {
                if !buf.is_empty() {
                    g.push(term(&buf, q)?);
                    buf.clear()
                }
                if c == '|' && !g.is_empty() {
                    groups.push(std::mem::take(&mut g))
                }
            } else {
                buf.push(c)
            }
        }
        if quote {
            let last = buf.trim_end();
            if !last.is_empty() {
                g.push(term(last, q)?)
            }
        }
        if !g.is_empty() {
            groups.push(g)
        }
        Ok(Self { groups })
    }
    pub fn check(&self, b: &Bucket, f: &ItemRef<'_>, full: &mut String) -> bool {
        full.clear();
        self.groups.is_empty()
            || self.groups.iter().any(|g| {
                g.iter().all(|t| {
                    let yes = match &t.rule {
                        Rule::Ascii(needle, path, py) => {
                            if *path && full.is_empty() {
                                full.push_str(&b.path);
                                full.push_str(f.name)
                            }
                            let matches = |s: &str| {
                                s.as_bytes().windows(needle.len()).any(|w| {
                                    w[0].to_ascii_lowercase() == needle.as_bytes()[0]
                                        && w.eq_ignore_ascii_case(needle.as_bytes())
                                })
                            };
                            matches(if *path { full.as_str() } else { f.name })
                                || (*py && f.phonetic.as_ref().is_some_and(|s| matches(s)))
                        }
                        Rule::Name(re, path, py) => {
                            if *path && full.is_empty() {
                                full.push_str(&b.path);
                                full.push_str(f.name)
                            }
                            re.is_match(if *path { full.as_str() } else { f.name })
                                || (*py && f.phonetic.as_ref().is_some_and(|p| re.is_match(p)))
                        }
                        Rule::Folder(v) => *v == f.folder,
                        Rule::Ext(v) => {
                            !f.folder && v.iter().any(|x| f.ext().eq_ignore_ascii_case(x))
                        }
                        Rule::Size(cmp, n, eq) => {
                            !f.folder && (f.size.cmp(n) == *cmp || (*eq && f.size == *n))
                        }
                    };
                    yes != t.not
                })
            })
    }
}

pub fn category(ext: &str) -> &'static str {
    match ext {
        "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pdf" | "md" | "txt" | "rtf" | "csv"
        | "epub" | "odt" | "pages" | "wps" | "et" | "ofd" => "doc",
        "png" | "jpg" | "jpeg" | "webp" | "avif" | "ico" | "heic" | "gif" | "raw" | "bmp"
        | "svg" | "tif" | "tiff" | "psd" => "image",
        "mp4" | "mkv" | "webm" | "wmv" | "avi" | "mov" | "m4v" | "flv" | "mpg" | "rmvb" => "video",
        "mp3" | "wav" | "ogg" | "flac" | "aac" | "m4a" | "wma" | "ape" | "opus" => "music",
        "zip" | "7z" | "rar" | "tgz" | "gz" | "bz2" | "tar" | "xz" | "cab" | "iso" | "zst" => {
            "archive"
        }
        "exe" | "msix" | "msi" | "appx" | "lnk" | "msixbundle" => "app",
        "rs" | "js" | "tsx" | "jsx" | "html" | "py" | "css" | "go" | "java" | "cpp" | "h"
        | "php" | "rb" | "toml" | "json" | "vue" | "ts" | "c" | "cs" | "kt" | "sql" | "sh"
        | "yaml" | "xml" => "code",
        _ => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hit(text: &str) -> bool {
        let b = Bucket {
            stamp: 0,
            path: r"D:\Team Files\".into(),
            items: Default::default(),
        };
        let f = crate::index::Item::new("年度报告 2026.PDF".into(), false, 2 << 20, 0);
        let items = crate::index::Items::from(vec![f]);
        Matcher::compile(&Query {
            text: text.into(),
            pinyin: true,
            ..Default::default()
        })
        .unwrap()
        .check(&b, &items.get(0), &mut String::new())
    }
    #[test]
    fn windows_paths() {
        assert!(hit(r#""D:\Team Files" ext:docx;pdf"#));
        assert!(!hit("C:"));
        assert!(hit("C:|D:"));
    }
    #[test]
    fn filters() {
        assert!(hit("file: !预算 *.pdf size:>=2MB"));
        assert!(!hit("folder:"));
        assert!(!hit("size:>2MB"));
        assert!(hit("size:<2.1mb"));
    }
    #[test]
    fn chinese() {
        assert!(hit("ndbg"));
        assert!(hit("niandu"));
        assert!(hit("报告 26"));
        assert!(!hit("!报告"));
    }
    #[test]
    fn syntax() {
        assert!(hit(r"regex:20\d\d\.pdf$"));
        assert!(!hit("???? 2026.PDF"));
        assert!(hit(r#""???? 2026.PDF""#));
        assert!(hit("不存在 | 年度"));
    }
    #[test]
    fn invalid() {
        assert!(Matcher::compile(&Query {
            text: "[".into(),
            regex: true,
            ..Default::default()
        })
        .is_err());
    }
}
