//! Правка настроек без переписывания файла: находим место и вставляем туда
//! текст. Комментарии, порядок и отступы остаются как были.
use crate::text::Lang;

use serde_json::Value;

#[derive(Debug, Clone, Copy)]
pub struct Node {
    pub start: usize,
    pub end: usize,
}

pub struct Item {
    pub key: Option<String>,
    /// Начало ключа (или значения в массиве).
    pub start: usize,
    pub value: Node,
}

/// Заменяет комментарии пробелами: смещения остаются теми же.
pub fn blank_comments(src: &str) -> String {
    let mut out = src.as_bytes().to_vec();
    let mut i = 0;
    let mut string = false;
    while i < out.len() {
        let c = out[i];
        if string {
            if c == b'\\' {
                i += 1;
            } else if c == b'"' {
                string = false;
            }
        } else if c == b'"' {
            string = true;
        } else if c == b'/' && out.get(i + 1) == Some(&b'/') {
            while i < out.len() && out[i] != b'\n' && out[i] != b'\r' {
                out[i] = b' ';
                i += 1;
            }
            continue;
        } else if c == b'/' && out.get(i + 1) == Some(&b'*') {
            let end = src[i + 2..].find("*/").map(|p| i + 2 + p + 2);
            let Some(end) = end else { break };
            for b in &mut out[i..end] {
                if *b != b'\n' && *b != b'\r' {
                    *b = b' ';
                }
            }
            i = end;
            continue;
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Разбор всего документа; `Err` — фраза serde о том, где сломано.
pub fn parse(clean: &str, lang: Lang) -> Result<Value, String> {
    serde_json::from_str(clean).map_err(|e| {
        let (line, col) = (e.line(), e.column());
        match lang {
            Lang::Ru => format!("строка {line}, столбец {col}"),
            Lang::En => format!("line {line}, column {col}"),
        }
    })
}

fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\r' | b'\n') {
        i += 1;
    }
    i
}

/// Конец значения, начинающегося с `i`. Документ уже проверен serde.
fn skip_value(b: &[u8], i: usize) -> usize {
    let mut j = i;
    let mut depth = 0usize;
    let mut string = false;
    while j < b.len() {
        let c = b[j];
        if string {
            if c == b'\\' {
                j += 1;
            } else if c == b'"' {
                string = false;
                if depth == 0 {
                    return j + 1;
                }
            }
        } else {
            match c {
                b'"' => string = true,
                b'{' | b'[' => depth += 1,
                b'}' | b']' => {
                    if depth == 0 {
                        return j;
                    }
                    depth -= 1;
                    if depth == 0 {
                        return j + 1;
                    }
                }
                b',' | b' ' | b'\t' | b'\r' | b'\n' if depth == 0 => return j,
                _ => {}
            }
        }
        j += 1;
    }
    j
}

/// Значение в начале документа.
pub fn root(clean: &str) -> Node {
    let b = clean.as_bytes();
    let start = skip_ws(b, 0);
    Node { start, end: skip_value(b, start) }
}

/// Поля объекта или элементы массива.
pub fn items(clean: &str, node: Node) -> Vec<Item> {
    let b = clean.as_bytes();
    let object = b.get(node.start) == Some(&b'{');
    let mut out = Vec::new();
    // Внутрь строк и чисел не заходим.
    if !object && b.get(node.start) != Some(&b'[') {
        return out;
    }
    let mut i = node.start + 1;
    loop {
        i = skip_ws(b, i);
        if i >= node.end.saturating_sub(1) {
            return out;
        }
        let start = i;
        let mut key = None;
        if object {
            let k = skip_value(b, i);
            key = serde_json::from_str::<String>(&clean[i..k]).ok();
            i = skip_ws(b, k);
            i = skip_ws(b, i + 1); // двоеточие
        }
        let end = skip_value(b, i);
        if end <= i {
            return out;
        }
        out.push(Item { key, start, value: Node { start: i, end } });
        i = skip_ws(b, end);
        if b.get(i) == Some(&b',') {
            i += 1;
        }
    }
}

pub fn member(clean: &str, node: Node, name: &str) -> Option<Node> {
    if clean.as_bytes().get(node.start) != Some(&b'{') {
        return None;
    }
    items(clean, node).into_iter().rfind(|i| i.key.as_deref() == Some(name)).map(|i| i.value)
}

pub struct Style {
    pub newline: &'static str,
    pub unit: String,
    /// Файл в одну строку — вставляем тоже в одну.
    pub compact: bool,
}

pub fn style(src: &str) -> Style {
    let newline = if src.contains("\r\n") { "\r\n" } else { "\n" };
    let unit = src
        .lines()
        .skip(1)
        .find_map(|l| {
            let ws: String = l.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
            (!ws.is_empty() && ws.len() < l.len()).then_some(ws)
        })
        .unwrap_or_else(|| "  ".into());
    Style { newline, unit, compact: !src.trim().is_empty() && !src.trim().contains('\n') }
}

/// Значение с отступом `base` для строк после первой.
pub fn pretty(v: &Value, st: &Style, base: &str) -> String {
    if st.compact {
        return v.to_string();
    }
    let inner = format!("{base}{}", st.unit);
    let nl = st.newline;
    match v {
        Value::Object(o) if !o.is_empty() => {
            let body: Vec<String> = o
                .iter()
                .map(|(k, x)| format!("{inner}{}: {}", Value::from(k.as_str()), pretty(x, st, &inner)))
                .collect();
            format!("{{{nl}{}{nl}{base}}}", body.join(&format!(",{nl}")))
        }
        Value::Array(a) if !a.is_empty() => {
            let body: Vec<String> = a.iter().map(|x| format!("{inner}{}", pretty(x, st, &inner))).collect();
            format!("[{nl}{}{nl}{base}]", body.join(&format!(",{nl}")))
        }
        other => other.to_string(),
    }
}

fn line_indent(src: &str, at: usize) -> &str {
    let line = src[..at].rfind('\n').map_or(0, |p| p + 1);
    let n = src[line..].len() - src[line..].trim_start_matches([' ', '\t']).len();
    &src[line..line + n]
}

/// Добавляет в конец объекта поле, в конец массива элемент.
pub fn append(src: &str, clean: &str, node: Node, key: Option<&str>, value: &Value, st: &Style) -> String {
    let list = items(clean, node);
    let close = node.end - 1;
    let base = line_indent(src, node.start).to_string();
    let inner = match list.first() {
        Some(first) if src[node.start..first.start].contains('\n') => line_indent(src, first.start).to_string(),
        _ => format!("{base}{}", st.unit),
    };
    let body = match key {
        Some(k) if st.compact => format!("{}:{}", Value::from(k), pretty(value, st, &inner)),
        Some(k) => format!("{}: {}", Value::from(k), pretty(value, st, &inner)),
        None => pretty(value, st, &inner),
    };
    let nl = st.newline;
    let mut out = src.to_string();
    // Скобка на своей строке: вставляем перед ней, не трогая комментарии выше.
    let close_line = src[..close].rfind('\n').map_or(0, |p| p + 1);
    let own_line = close_line > node.start && src[close_line..close].trim().is_empty();
    match list.last() {
        Some(last) if own_line && !st.compact => {
            out.insert_str(close_line, &format!("{inner}{body}{nl}"));
            out.insert(last.value.end, ',');
        }
        Some(last) if st.compact => out.insert_str(last.value.end, &format!(",{body}")),
        Some(last) => out.insert_str(last.value.end, &format!(",{nl}{inner}{body}")),
        None if st.compact => out.insert_str(close, &body),
        None if own_line => out.insert_str(close_line, &format!("{inner}{body}{nl}")),
        None => out.insert_str(close, &format!("{nl}{inner}{body}{nl}{base}")),
    }
    out
}

/// Убирает поле или элемент номер `index` вместе с его запятой.
pub fn remove(src: &str, clean: &str, node: Node, index: usize) -> String {
    let list = items(clean, node);
    let Some(item) = list.get(index) else { return src.to_string() };
    let (mut from, mut to) = (item.start, item.value.end);
    if let Some(prev) = index.checked_sub(1).and_then(|i| list.get(i)) {
        // Запятая перед элементом (комментарии между ними остаются).
        let comma = clean[prev.value.end..from].find(',').map(|p| prev.value.end + p);
        let line = src[..from].rfind('\n').map_or(0, |p| p + 1);
        if src[line..from].trim().is_empty() && line > prev.value.end {
            from = line - 1;
            if src[..from].ends_with('\r') {
                from -= 1;
            }
        }
        let mut out = src.to_string();
        out.replace_range(from..to, "");
        if let Some(c) = comma {
            out.remove(c);
        }
        return out;
    }
    if list.len() > 1 {
        // До запятой и пустоты за ней: комментарий перед следующим остаётся.
        if let Some(comma) = clean[to..].find(',') {
            to += comma + 1;
            to += src[to..].len() - src[to..].trim_start().len();
        }
    } else {
        // Единственный: остаётся пустой объект или массив.
        from = node.start + 1;
        to = node.end - 1;
    }
    let mut out = src.to_string();
    out.replace_range(from..to, "");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn add(src: &str, key: &str, v: Value) -> String {
        let clean = blank_comments(src);
        append(src, &clean, root(&clean), Some(key), &v, &style(src))
    }

    #[test]
    fn keeps_layout_and_comments() {
        let src = "{\r\n    \"a\": 1 // раз\r\n}\r\n";
        let out = add(src, "b", json!([2]));
        assert_eq!(out, "{\r\n    \"a\": 1, // раз\r\n    \"b\": [\r\n        2\r\n    ]\r\n}\r\n");
        assert!(parse(&blank_comments(&out), Lang::Ru).is_ok());
        let clean = blank_comments(&out);
        let back = remove(&out, &clean, root(&clean), 1);
        assert_eq!(parse(&blank_comments(&back), Lang::Ru), Ok(json!({"a": 1})));
    }

    #[test]
    fn strings_are_not_containers() {
        let src = "{\"a\": \"см. ] выше\", \"b\": 1}";
        let a = member(src, root(src), "a").expect("поле");
        assert!(items(src, a).is_empty());
    }

    #[test]
    fn removing_first_keeps_the_next_comment() {
        let src = "[\n  1,\n  // мой\n  2\n]";
        let clean = blank_comments(src);
        assert_eq!(remove(src, &clean, root(&clean), 0), "[\n  // мой\n  2\n]");
    }

    #[test]
    fn compact_and_empty() {
        assert_eq!(add("{\"a\":1}", "b", json!({"c": 2})), "{\"a\":1,\"b\":{\"c\":2}}");
        assert_eq!(add("{}", "b", json!(1)), "{\"b\":1}");
        assert_eq!(add("{\n}\n", "b", json!(1)), "{\n  \"b\": 1\n}\n");
    }
}
