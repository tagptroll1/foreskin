//! Typed access to tool arguments. A `null` counts as left out; a wrong type is an error the
//! model can fix.

use serde_json::{Map, Value};

#[derive(Clone, Copy)]
pub(crate) struct Args<'a>(pub &'a Map<String, Value>);

fn wrong(key: &str, expected: &str) -> String {
    format!("'{key}' must be {expected}")
}

pub(crate) fn missing(key: &str) -> String {
    format!("'{key}' is required")
}

impl<'a> Args<'a> {
    fn value(&self, key: &str) -> Option<&'a Value> {
        self.0.get(key).filter(|value| !value.is_null())
    }

    pub fn has(&self, key: &str) -> bool {
        self.value(key).is_some()
    }

    /// Given as an explicit `null`.
    pub fn is_null(&self, key: &str) -> bool {
        self.0.get(key).is_some_and(Value::is_null)
    }

    pub fn str(&self, key: &str) -> Result<Option<&'a str>, String> {
        self.value(key)
            .map(|value| value.as_str().ok_or_else(|| wrong(key, "a string")))
            .transpose()
    }

    pub fn required_str(&self, key: &str) -> Result<&'a str, String> {
        self.str(key)?.ok_or_else(|| missing(key))
    }

    pub fn f64(&self, key: &str) -> Result<Option<f64>, String> {
        self.value(key)
            .map(|value| {
                value
                    .as_f64()
                    .filter(|number| number.is_finite())
                    .ok_or_else(|| wrong(key, "a number"))
            })
            .transpose()
    }

    pub fn bool(&self, key: &str) -> Result<Option<bool>, String> {
        self.value(key)
            .map(|value| value.as_bool().ok_or_else(|| wrong(key, "true or false")))
            .transpose()
    }

    pub fn i64(&self, key: &str) -> Result<Option<i64>, String> {
        self.value(key)
            .map(|value| value.as_i64().ok_or_else(|| wrong(key, "an integer")))
            .transpose()
    }

    pub fn required_i64(&self, key: &str) -> Result<i64, String> {
        self.i64(key)?.ok_or_else(|| missing(key))
    }

    pub fn i32(&self, key: &str) -> Result<Option<i32>, String> {
        self.i64(key)?
            .map(|value| i32::try_from(value).map_err(|_| wrong(key, "a 32 bit integer")))
            .transpose()
    }

    /// A count between 1 and `max`, `default` when left out.
    pub fn count(&self, key: &str, default: usize, max: usize) -> Result<usize, String> {
        match self.i64(key)? {
            None => Ok(default),
            Some(value) => usize::try_from(value)
                .ok()
                .filter(|&value| (1..=max).contains(&value))
                .ok_or_else(|| wrong(key, &format!("between 1 and {max}"))),
        }
    }

    pub fn array(&self, key: &str) -> Result<Option<&'a Vec<Value>>, String> {
        self.value(key)
            .map(|value| value.as_array().ok_or_else(|| wrong(key, "an array")))
            .transpose()
    }

    pub fn object(&self, key: &str) -> Result<Option<Args<'a>>, String> {
        self.value(key)
            .map(|value| value.as_object().map(Args).ok_or_else(|| wrong(key, "an object")))
            .transpose()
    }

    /// Integers of an array argument.
    pub fn i64_list(&self, key: &str) -> Result<Option<Vec<i64>>, String> {
        let Some(values) = self.array(key)? else {
            return Ok(None);
        };
        values
            .iter()
            .map(|value| value.as_i64().ok_or_else(|| wrong(key, "an array of integers")))
            .collect::<Result<Vec<_>, _>>()
            .map(Some)
    }
}
