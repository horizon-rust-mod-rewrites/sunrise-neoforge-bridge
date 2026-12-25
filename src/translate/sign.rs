//! The text of signs (`767 -> 777`).
//!
//! 1.21.1 saves each line of a sign as a string of JSON. 26.3 saves the text component itself, and
//! would show the JSON to the player.

use crate::wire::{read_nbt_value, write_nbt_value, NbtValue, Reader, WireResult, Writer};
use std::collections::BTreeMap;

/// Lists and objects of a text component can go this deep.
const MAX_JSON_DEPTH: usize = 64;

/// Translate the data of a block entity. Only signs differ in what the client uses.
pub fn translate_block_entity_nbt(nbt: &[u8]) -> WireResult<Vec<u8>> {
    let NbtValue::Compound(mut root) = read_nbt_value(&mut Reader::new(nbt))? else {
        return Ok(nbt.to_vec());
    };
    let mut is_sign = false;
    for side in ["front_text", "back_text"] {
        let Some(NbtValue::Compound(side)) = root.get_mut(side) else {
            continue;
        };
        for lines in ["messages", "filtered_messages"] {
            if let Some(NbtValue::List(lines)) = side.get_mut(lines) {
                is_sign = true;
                let parsed = std::mem::take(lines).into_iter().map(component);
                *lines = same_kind(parsed.collect());
            }
        }
    }
    if !is_sign {
        return Ok(nbt.to_vec());
    }
    let mut w = Writer::with_capacity(nbt.len());
    write_nbt_value(&mut w, &NbtValue::Compound(root));
    Ok(w.data)
}

/// The component in a line of a sign. A line that is not JSON stays as it is.
fn component(line: NbtValue) -> NbtValue {
    let NbtValue::String(json) = &line else {
        return line;
    };
    parse_json(json).unwrap_or(line)
}

/// Parse a JSON text component into NBT, with the names that 26.3 uses.
fn parse_json(json: &str) -> Option<NbtValue> {
    let mut parser = Parser { rest: json };
    let value = parser.value(0)?;
    parser.skip_space();
    if parser.rest.is_empty() {
        value
    } else {
        None
    }
}

struct Parser<'a> {
    rest: &'a str,
}

impl Parser<'_> {
    fn skip_space(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
    }

    fn eat(&mut self, token: &str) -> bool {
        self.skip_space();
        match self.rest.strip_prefix(token) {
            Some(rest) => {
                self.rest = rest;
                true
            }
            None => false,
        }
    }

    /// The outer `None` is an error, and the inner one is `null`.
    fn value(&mut self, depth: usize) -> Option<Option<NbtValue>> {
        if depth > MAX_JSON_DEPTH {
            return None;
        }
        self.skip_space();
        Some(Some(match self.rest.chars().next()? {
            '{' => self.object(depth)?,
            '[' => self.list(depth)?,
            '"' => NbtValue::String(self.string()?),
            _ if self.eat("null") => return Some(None),
            _ if self.eat("true") => NbtValue::Byte(1),
            _ if self.eat("false") => NbtValue::Byte(0),
            _ => self.number()?,
        }))
    }

    fn object(&mut self, depth: usize) -> Option<NbtValue> {
        self.eat("{");
        let mut fields = BTreeMap::new();
        if self.eat("}") {
            return Some(NbtValue::Compound(fields));
        }
        loop {
            self.skip_space();
            let name = self.string()?;
            if !self.eat(":") {
                return None;
            }
            match (name.as_str(), self.value(depth + 1)?) {
                (_, None) => {}
                ("clickEvent", Some(event)) => {
                    fields.insert("click_event".to_string(), click_event(event));
                }
                // Signs never show it, and 26.3 has another form of it.
                ("hoverEvent", Some(_)) => {}
                (_, Some(value)) => {
                    fields.insert(name, value);
                }
            }
            if self.eat("}") {
                return Some(NbtValue::Compound(fields));
            }
            if !self.eat(",") {
                return None;
            }
        }
    }

    fn list(&mut self, depth: usize) -> Option<NbtValue> {
        self.eat("[");
        let mut items = Vec::new();
        if self.eat("]") {
            return Some(NbtValue::List(items));
        }
        loop {
            items.extend(self.value(depth + 1)?);
            if self.eat("]") {
                return Some(NbtValue::List(same_kind(items)));
            }
            if !self.eat(",") {
                return None;
            }
        }
    }

    fn string(&mut self) -> Option<String> {
        let mut chars = self.rest.strip_prefix('"')?.chars();
        let mut out = String::new();
        loop {
            match chars.next()? {
                '"' => break,
                '\\' => match chars.next()? {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    'b' => out.push('\u{8}'),
                    'f' => out.push('\u{c}'),
                    'u' => {
                        let mut unit = hex4(&mut chars)?;
                        if (0xD800..0xDC00).contains(&unit) {
                            // Two escapes together are one character.
                            if chars.next()? != '\\' || chars.next()? != 'u' {
                                return None;
                            }
                            let low = hex4(&mut chars)?.checked_sub(0xDC00)?;
                            if low >= 0x400 {
                                return None;
                            }
                            unit = 0x10000 + ((unit - 0xD800) << 10) + low;
                        }
                        out.push(char::from_u32(unit)?);
                    }
                    other => out.push(other),
                },
                other => out.push(other),
            }
        }
        self.rest = chars.as_str();
        Some(out)
    }

    fn number(&mut self) -> Option<NbtValue> {
        let is_part = |c: char| c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | 'e' | 'E');
        let end = self.rest.find(|c| !is_part(c)).unwrap_or(self.rest.len());
        let (number, rest) = self.rest.split_at(end);
        self.rest = rest;
        match number.parse() {
            Ok(whole) => Some(NbtValue::Int(whole)),
            Err(_) => number.parse().ok().map(NbtValue::Double),
        }
    }
}

fn hex4(chars: &mut std::str::Chars<'_>) -> Option<u32> {
    (0..4).try_fold(0, |unit, _| Some(unit * 16 + chars.next()?.to_digit(16)?))
}

/// 26.3 names what the event acts on, where 1.21.1 calls it `value` for all of them.
fn click_event(event: NbtValue) -> NbtValue {
    let NbtValue::Compound(mut event) = event else {
        return event;
    };
    let name = match event.get("action") {
        Some(NbtValue::String(action)) => match action.as_str() {
            "open_url" => "url",
            "run_command" | "suggest_command" => "command",
            _ => "value",
        },
        _ => "value",
    };
    if let Some(value) = event.remove("value") {
        event.insert(name.to_string(), value);
    }
    NbtValue::Compound(event)
}

/// A list in NBT holds one kind of value. If these are of several, they all become components.
fn same_kind(items: Vec<NbtValue>) -> Vec<NbtValue> {
    let mut kinds = items.iter().map(std::mem::discriminant);
    let first = kinds.next();
    if kinds.all(|kind| Some(kind) == first) {
        return items;
    }
    let text = |text: String| BTreeMap::from([("text".to_string(), NbtValue::String(text))]);
    let as_component = |item| match item {
        NbtValue::Compound(_) => item,
        NbtValue::List(parts) => {
            let mut whole = text(String::new());
            whole.insert("extra".to_string(), NbtValue::List(parts));
            NbtValue::Compound(whole)
        }
        NbtValue::Int(number) => NbtValue::Compound(text(number.to_string())),
        NbtValue::Double(number) => NbtValue::Compound(text(number.to_string())),
        other => NbtValue::Compound(text(other.to_plain_text())),
    };
    items.into_iter().map(as_component).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> NbtValue {
        NbtValue::String(text.to_string())
    }

    fn compound<const N: usize>(fields: [(&str, NbtValue); N]) -> NbtValue {
        NbtValue::Compound(fields.map(|(name, value)| (name.to_string(), value)).into())
    }

    fn sign(messages: Vec<NbtValue>) -> Vec<u8> {
        let side = compound([
            ("color", text("red")),
            ("messages", NbtValue::List(messages)),
        ]);
        let mut w = Writer::new();
        write_nbt_value(&mut w, &compound([("front_text", side)]));
        w.data
    }

    #[test]
    fn plain_lines_lose_their_quotes() {
        let old = sign(vec![text(r#""""#), text(r#""Say \"hi\"""#), text(r#""\u00e9 \ud83d\ude00""#)]);
        let new = sign(vec![text(""), text("Say \"hi\""), text("\u{e9} \u{1f600}")]);
        assert_eq!(translate_block_entity_nbt(&old).unwrap(), new);
    }

    #[test]
    fn styled_lines_become_components() {
        let line = r##"{"bold": true, "color": "#ff0000", "extra": ["a", {"text": "b"}, 3], "text": ""}"##;
        let part = |part| compound([("text", text(part))]);
        let styled = compound([
            ("bold", NbtValue::Byte(1)),
            ("color", text("#ff0000")),
            ("extra", NbtValue::List(vec![part("a"), part("b"), part("3")])),
            ("text", text("")),
        ]);
        // The plain line has to be of the same kind as the styled one.
        let old = sign(vec![text(line), text(r#""plain""#)]);
        let new = sign(vec![styled, part("plain")]);
        assert_eq!(translate_block_entity_nbt(&old).unwrap(), new);
    }

    #[test]
    fn events_have_their_new_names() {
        let line = r#"{"text":"x","clickEvent":{"action":"run_command","value":"/help"},"hoverEvent":{"action":"show_text","contents":"y"}}"#;
        let click = compound([("action", text("run_command")), ("command", text("/help"))]);
        let expected = compound([("click_event", click), ("text", text("x"))]);
        assert_eq!(parse_json(line), Some(expected));
    }

    #[test]
    fn a_line_that_is_not_json_stays() {
        let deep = "[".repeat(100_000);
        for line in ["", "{", "[1,", "\"a\" b", r#""\ud83d""#, "nothing", &deep] {
            assert_eq!(component(text(line)), text(line));
        }
    }

    #[test]
    fn other_block_entities_keep_their_bytes() {
        let mut w = Writer::new();
        write_nbt_value(&mut w, &compound([("Items", NbtValue::Int(3))]));
        assert_eq!(translate_block_entity_nbt(&w.data).unwrap(), w.data);
        assert_eq!(translate_block_entity_nbt(&[0]).unwrap(), [0]);
    }
}
