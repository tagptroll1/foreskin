//! The parts of .NET's `System.Text.Json` behavior serde_json does differently
//! (`GraphSaveJsonOptions.cs`): how numbers and strings are written, and numbers given as
//! strings.

use std::io;
use std::str::FromStr;

use serde::de::{DeserializeOwned, Error as _};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use serde_json::ser::{CharEscape, CompactFormatter, Formatter, PrettyFormatter, Serializer};

pub(super) fn to_string(value: &impl Serialize, indented: bool) -> String {
    let mut out = Vec::new();
    let result = if indented {
        value.serialize(&mut Serializer::with_formatter(&mut out, Stj(PrettyFormatter::new())))
    } else {
        value.serialize(&mut Serializer::with_formatter(&mut out, Stj(CompactFormatter)))
    };
    result.expect("save documents have string keys and writing to memory cannot fail");
    String::from_utf8(out).expect("serde_json writes UTF-8")
}

/// A number, or a string holding one (`JsonNumberHandling.AllowReadingFromString`).
pub(super) fn from_value<T: DeserializeOwned + FromStr>(value: Value) -> Result<T, String> {
    match value {
        Value::String(text) => text.parse().map_err(|_| format!("not a number: {text:?}")),
        other => T::deserialize(other).map_err(|error| error.to_string()),
    }
}

pub(super) fn number<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + FromStr,
{
    from_value(Value::deserialize(deserializer)?).map_err(D::Error::custom)
}

pub(super) fn optional_number<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned + FromStr,
{
    match Value::deserialize(deserializer)? {
        Value::Null => Ok(None),
        value => from_value(value).map(Some).map_err(D::Error::custom),
    }
}

/// .NET's shortest round-trip form, given Rust's two shortest forms of the same number:
/// no `.0` on whole numbers, and `1E+15` style below 0.0001 or beyond `precision` digits.
fn dotnet_number(plain: String, scientific: &str, precision: i32) -> String {
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return plain;
    };
    let Ok(exponent) = exponent.parse::<i32>() else {
        return plain;
    };
    if (-4..precision).contains(&exponent) || plain == "0" || plain == "-0" {
        return plain;
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{mantissa}E{sign}{:02}", exponent.unsigned_abs())
}

struct Stj<F>(F);

impl<F: Formatter> Formatter for Stj<F> {
    fn write_f32<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: f32) -> io::Result<()> {
        let text = dotnet_number(format!("{value}"), &format!("{value:e}"), 7);
        writer.write_all(text.as_bytes())
    }

    fn write_f64<W: ?Sized + io::Write>(&mut self, writer: &mut W, value: f64) -> io::Result<()> {
        let text = dotnet_number(format!("{value}"), &format!("{value:e}"), 15);
        writer.write_all(text.as_bytes())
    }

    /// The default encoder escapes everything outside ASCII and what is unsafe in HTML.
    fn write_string_fragment<W: ?Sized + io::Write>(&mut self, writer: &mut W, fragment: &str) -> io::Result<()> {
        for c in fragment.chars() {
            if c.is_ascii() && !matches!(c, '<' | '>' | '&' | '\'' | '+' | '`' | '\u{7f}') {
                writer.write_all(&[c as u8])?;
            } else {
                for unit in c.encode_utf16(&mut [0; 2]) {
                    write!(writer, "\\u{unit:04X}")?;
                }
            }
        }
        Ok(())
    }

    fn write_char_escape<W: ?Sized + io::Write>(&mut self, writer: &mut W, escape: CharEscape) -> io::Result<()> {
        match escape {
            CharEscape::Quote => writer.write_all(b"\\u0022"),
            CharEscape::AsciiControl(byte) => write!(writer, "\\u{byte:04X}"),
            other => self.0.write_char_escape(writer, other),
        }
    }

    fn begin_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.begin_array(writer)
    }

    fn end_array<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.end_array(writer)
    }

    fn begin_array_value<W: ?Sized + io::Write>(&mut self, writer: &mut W, first: bool) -> io::Result<()> {
        self.0.begin_array_value(writer, first)
    }

    fn end_array_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.end_array_value(writer)
    }

    fn begin_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.begin_object(writer)
    }

    fn end_object<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.end_object(writer)
    }

    fn begin_object_key<W: ?Sized + io::Write>(&mut self, writer: &mut W, first: bool) -> io::Result<()> {
        self.0.begin_object_key(writer, first)
    }

    fn end_object_key<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.end_object_key(writer)
    }

    fn begin_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.begin_object_value(writer)
    }

    fn end_object_value<W: ?Sized + io::Write>(&mut self, writer: &mut W) -> io::Result<()> {
        self.0.end_object_value(writer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_written_as_dotnet_writes_them() {
        let numbers = [1.0, -0.5, 1000.0000000000001, 1e14, 1e15, 0.0001, 0.00001, 1.5e-7, 0.0];
        assert_eq!(
            to_string(&numbers, false),
            "[1,-0.5,1000.0000000000001,100000000000000,1E+15,0.0001,1E-05,1.5E-07,0]"
        );
        assert_eq!(to_string(&[0.909_090_9_f32, 1.0, 1e7], false), "[0.9090909,1,1E+07]");
    }

    #[test]
    fn strings_are_escaped_as_dotnet_escapes_them() {
        let written = to_string(&"§a\"<+\n\u{1}", false);
        // `~` stands for the backslash of a `u` escape.
        assert_eq!(written, r#""~u00A7a~u0022~u003C~u002B\n~u0001""#.replace('~', "\\"));
    }
}
