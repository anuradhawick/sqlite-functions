//! Example SQLite extension containing scalar and aggregate functions.

use std::io::Cursor;

use heck::{ToLowerCamelCase as _, ToUpperCamelCase as _};
use sqlite_functions::rusqlite::functions::{Aggregate, Context};
use sqlite_functions::rusqlite::types::{Type, ValueRef};
use sqlite_functions::rusqlite::{Connection, Error, Result};
use sqlite_functions::{Arity, FunctionOptions, register_aggregate, register_scalar};

struct CapitalConcat;

impl Aggregate<Option<String>, Option<String>> for CapitalConcat {
    fn init(&self, _: &mut Context<'_>) -> Result<Option<String>> {
        Ok(None)
    }

    fn step(&self, ctx: &mut Context<'_>, output: &mut Option<String>) -> Result<()> {
        if let Some(value) = ctx.get::<Option<String>>(0)? {
            output
                .get_or_insert_with(String::new)
                .push_str(&value.to_upper_camel_case());
        }
        Ok(())
    }

    fn finalize(
        &self,
        _: &mut Context<'_>,
        output: Option<Option<String>>,
    ) -> Result<Option<String>> {
        Ok(output.flatten())
    }
}

/// Register every function provided by this example.
pub fn register_functions(connection: &Connection) -> Result<()> {
    let safe_indexed_function = |name| {
        FunctionOptions::new(name, Arity::Exact(1))
            .deterministic()
            .innocuous()
    };

    register_scalar(connection, safe_indexed_function("to_camel_case"), |ctx| {
        ctx.get::<Option<String>>(0)
            .map(|value| value.map(|value| value.to_lower_camel_case()))
    })?;

    register_scalar(
        connection,
        safe_indexed_function("murmur3_32"),
        |ctx| match ctx.get_raw(0) {
            ValueRef::Null => Ok(None),
            ValueRef::Text(value) | ValueRef::Blob(value) => {
                let hash = murmur3::murmur3_32(&mut Cursor::new(value), 0)
                    .map_err(|error| Error::UserFunctionError(Box::new(error)))?;
                Ok(Some(i64::from(hash)))
            }
            ValueRef::Integer(_) => Err(Error::InvalidFunctionParameterType(0, Type::Integer)),
            ValueRef::Real(_) => Err(Error::InvalidFunctionParameterType(0, Type::Real)),
        },
    )?;

    register_aggregate(
        connection,
        FunctionOptions::new("capital_concat", Arity::Exact(1))
            .deterministic()
            .innocuous(),
        CapitalConcat,
    )
}

#[cfg(feature = "loadable-extension")]
sqlite_functions::export_extension!(register_functions);
