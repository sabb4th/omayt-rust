//! JSON used at the boundaries with yt-dlp, ffprobe, mpv and existing omayt data.
//! Keep numbers in their original representation when updating an existing file.
use std::collections::BTreeMap;
use std::fmt::{self, Display, Formatter};
use std::io::{self, ErrorKind};
use std::ops::Index;

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Value {
    #[default]
    Null,
    Bool(bool),
    Number(String),
    Text(String),
    Array(Vec<Value>),
    Object(BTreeMap<String, Value>),
}

macro_rules! obj {
    ($($name:expr => $value:expr),* $(,)?) => {{
        let mut object = $crate::json::Value::object();
        $(object.set($name, $value);)*
        object
    }};
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Self::Text(s.into())
    }
}
impl From<String> for Value {
    fn from(s: String) -> Self {
        Self::Text(s)
    }
}
impl From<bool> for Value {
    fn from(v: bool) -> Self {
        Self::Bool(v)
    }
}
impl From<u64> for Value {
    fn from(v: u64) -> Self {
        Self::Number(v.to_string())
    }
}
impl From<usize> for Value {
    fn from(v: usize) -> Self {
        Self::Number(v.to_string())
    }
}
impl Index<&str> for Value {
    type Output = Self;
    fn index(&self, key: &str) -> &Self {
        if let Self::Object(fields) = self {
            if let Some(value) = fields.get(key) {
                return value;
            }
        }
        &Self::Null
    }
}

impl Value {
    pub fn object() -> Self {
        Self::Object(BTreeMap::new())
    }

    pub fn set(&mut self, key: &str, v: impl Into<Value>) {
        if !matches!(self, Self::Object(_)) {
            *self = Self::object();
        }
        if let Self::Object(fields) = self {
            fields.insert(key.into(), v.into());
        }
    }

    pub fn take(&mut self, key: &str) -> Self {
        match self {
            Self::Object(fields) => fields.remove(key).unwrap_or_default(),
            _ => Self::Null,
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Self::Text(s) | Self::Number(s) => s,
            _ => "",
        }
    }

    pub fn first(&self, keys: &[&str]) -> &str {
        keys.iter()
            .map(|k| self[*k].text())
            .find(|s| !s.is_empty())
            .unwrap_or("")
    }

    pub fn num(&self) -> u64 {
        let s = self.text();
        s.parse()
            .unwrap_or_else(|_| s.parse::<f64>().unwrap_or_default() as u64)
    }

    pub fn yes(&self) -> bool {
        matches!(self, Self::Bool(true))
    }

    pub fn list(&self) -> &[Self] {
        match self {
            Self::Array(a) => a,
            _ => &[],
        }
    }

    pub fn into_list(self) -> Vec<Self> {
        match self {
            Self::Array(items) => items,
            _ => Vec::new(),
        }
    }

    pub fn parse(bytes: &[u8]) -> io::Result<Self> {
        let mut p = Parser(std::str::from_utf8(bytes).map_err(|_| invalid())?);
        let v = p.value(0)?;
        p.space();
        if !p.0.is_empty() {
            return Err(invalid());
        }
        Ok(v)
    }

    // Legacy ytfzf history and line-delimited yt-dlp output can contain several roots.
    pub fn sequence(s: &str) -> io::Result<Vec<Self>> {
        let mut p = Parser(s);
        let mut values = Vec::new();
        p.space();
        while !p.0.is_empty() {
            values.push(p.value(0)?);
            p.space();
        }
        Ok(values)
    }
}

fn quoted(s: &str, f: &mut Formatter<'_>) -> fmt::Result {
    f.write_str("\"")?;
    // Copy unescaped runs in one call instead of formatting each character.
    let mut start = 0;
    for (i, b) in s.bytes().enumerate() {
        if b == b'"' || b == b'\\' || b < 0x20 {
            f.write_str(&s[start..i])?;
            match b {
                b'"' => f.write_str("\\\"")?,
                b'\\' => f.write_str("\\\\")?,
                _ => write!(f, "\\u{:04x}", b)?,
            }
            start = i + 1;
        }
    }
    f.write_str(&s[start..])?;
    f.write_str("\"")
}

impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Null => f.write_str("null"),
            Self::Bool(b) => write!(f, "{b}"),
            Self::Number(n) => f.write_str(n),
            Self::Text(s) => quoted(s, f),
            Self::Array(a) => {
                f.write_str("[")?;
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    write!(f, "{v}")?;
                }
                f.write_str("]")
            }
            Self::Object(m) => {
                f.write_str("{")?;
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 {
                        f.write_str(",")?;
                    }
                    quoted(k, f)?;
                    write!(f, ":{v}")?;
                }
                f.write_str("}")
            }
        }
    }
}

struct Parser<'a>(&'a str);

fn invalid() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "Invalid JSON")
}

impl Parser<'_> {
    fn space(&mut self) {
        let n = self
            .0
            .bytes()
            .take_while(|b| matches!(b, b' ' | b'\r' | b'\n' | b'\t'))
            .count();
        self.0 = &self.0[n..];
    }

    fn eat(&mut self, prefix: &str) -> bool {
        if let Some(rest) = self.0.strip_prefix(prefix) {
            self.0 = rest;
            true
        } else {
            false
        }
    }

    fn hex(&mut self) -> io::Result<u32> {
        let s = self.0.get(..4).ok_or_else(invalid)?;
        if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        self.0 = &self.0[4..];
        u32::from_str_radix(s, 16).map_err(|_| invalid())
    }

    fn string(&mut self) -> io::Result<String> {
        if !self.eat("\"") {
            return Err(invalid());
        }
        // Fast path: most JSON keys and values contain no escape sequences.
        let first = self
            .0
            .bytes()
            .position(|b| b == b'"' || b == b'\\' || b < b' ')
            .ok_or_else(invalid)?;
        if self.0.as_bytes()[first] == b'"' {
            let out = self.0[..first].to_owned();
            self.0 = &self.0[first + 1..];
            return Ok(out);
        }
        let mut out = String::with_capacity(first + 16);
        out.push_str(&self.0[..first]);
        self.0 = &self.0[first..];
        loop {
            if self.eat("\"") {
                return Ok(out);
            }
            if !self.eat("\\") {
                return Err(invalid());
            }
            let esc = self.0.chars().next().ok_or_else(invalid)?;
            self.0 = &self.0[esc.len_utf8()..];
            out.push(match esc {
                '"' | '\\' | '/' => esc,
                'b' => '\x08',
                'f' => '\x0c',
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                'u' => {
                    let mut u = self.hex()?;
                    if (0xd800..=0xdbff).contains(&u) {
                        if !self.eat("\\u") {
                            return Err(invalid());
                        }
                        let low = self.hex()?;
                        if !(0xdc00..=0xdfff).contains(&low) {
                            return Err(invalid());
                        }
                        u = 0x10000 + ((u - 0xd800) << 10) + low - 0xdc00;
                    }
                    char::from_u32(u).ok_or_else(invalid)?
                }
                _ => return Err(invalid()),
            });
            // Byte scan: the delimiters are ASCII, so the index is a char boundary.
            let n = self
                .0
                .bytes()
                .position(|b| b == b'"' || b == b'\\' || b < b' ')
                .ok_or_else(invalid)?;
            out.push_str(&self.0[..n]);
            self.0 = &self.0[n..];
        }
    }

    fn digits(&mut self) -> io::Result<()> {
        let n = self.0.bytes().take_while(u8::is_ascii_digit).count();
        if n == 0 {
            return Err(invalid());
        }
        self.0 = &self.0[n..];
        Ok(())
    }

    fn value(&mut self, depth: u8) -> io::Result<Value> {
        if depth > 128 {
            return Err(invalid());
        }
        self.space();
        if self.eat("null") {
            return Ok(Value::Null);
        }
        if self.eat("true") {
            return Ok(true.into());
        }
        if self.eat("false") {
            return Ok(false.into());
        }
        if self.0.starts_with('"') {
            return Ok(self.string()?.into());
        }
        if self.eat("{") {
            let mut out = Value::object();
            self.space();
            if self.eat("}") {
                return Ok(out);
            }
            loop {
                self.space();
                let key = self.string()?;
                self.space();
                if !self.eat(":") {
                    return Err(invalid());
                }
                let value = self.value(depth + 1)?;
                if let Value::Object(fields) = &mut out {
                    fields.insert(key, value);
                }
                self.space();
                if self.eat("}") {
                    return Ok(out);
                }
                if !self.eat(",") {
                    return Err(invalid());
                }
            }
        }
        if self.eat("[") {
            let mut out = Vec::new();
            self.space();
            if self.eat("]") {
                return Ok(Value::Array(out));
            }
            loop {
                out.push(self.value(depth + 1)?);
                self.space();
                if self.eat("]") {
                    return Ok(Value::Array(out));
                }
                if !self.eat(",") {
                    return Err(invalid());
                }
            }
        }
        let start = self.0;
        self.eat("-");
        if !self.eat("0") {
            self.digits()?;
        }
        if self.eat(".") {
            self.digits()?;
        }
        if self.eat("e") || self.eat("E") {
            if !self.eat("-") {
                self.eat("+");
            }
            self.digits()?;
        }
        Ok(Value::Number(start[..start.len() - self.0.len()].into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_and_numbers_round_trip() {
        let src = br#"{"title":"ol\u00e1 \ud83c\udfac\n\"\\","n":-5.50e+7,"a":[true,false,null]}"#;
        let v = Value::parse(src).unwrap();
        assert_eq!(v["title"].text(), "olá 🎬\n\"\\");
        assert_eq!(Value::parse(v.to_string().as_bytes()).unwrap(), v);
        assert_eq!(Value::sequence("[]\n[{}]").unwrap().len(), 2);
    }
    #[test]
    fn rejects_broken_data() {
        for s in [
            "01",
            "[1,]",
            "{",
            "1e",
            r#""\udfff""#,
            r#""\ud800\u1234""#,
            "[]x",
        ] {
            assert!(Value::parse(s.as_bytes()).is_err(), "{s}");
        }
    }
}
