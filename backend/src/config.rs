use anyhow::{bail, Context, Result};
use std::{env, fs};

pub fn optional(name: &str) -> Result<Option<String>> {
    let file_name = format!("{name}_FILE");
    if let Ok(path) = env::var(&file_name) {
        let value = fs::read_to_string(&path)
            .with_context(|| format!("failed to read configuration file from {file_name}"))?;
        return Ok(Some(value.trim_end_matches(['\r', '\n']).to_owned()));
    }

    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(env::VarError::NotPresent) => Ok(None),
        Err(error) => Err(error).with_context(|| format!("failed to read {name}")),
    }
}

pub fn required(name: &str) -> Result<String> {
    match optional(name)? {
        Some(value) if !value.is_empty() => Ok(value),
        _ => bail!("{name} must be configured"),
    }
}

pub fn is_production() -> bool {
    env::var("APP_ENV").is_ok_and(|environment| environment.eq_ignore_ascii_case("production"))
}
