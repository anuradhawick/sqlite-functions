//! Example SQLite extension containing two deterministic scalar functions.

use std::io::Cursor;

use heck::ToLowerCamelCase as _;
use sqlite_functions::rusqlite::types::{Type, ValueRef};
use sqlite_functions::rusqlite::{Connection, Error, Result};
use sqlite_functions::{Arity, FunctionOptions, register_scalar};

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
    )
}

#[cfg(feature = "loadable-extension")]
sqlite_functions::export_extension!(register_functions);
