use crate::config;
use anyhow::{bail, Result};
use argon2::password_hash::{rand_core::OsRng, SaltString};
use argon2::{Argon2, Params, PasswordHash, PasswordHasher, PasswordVerifier};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

pub const MAX_PASSWORD_BYTES: usize = 1024;
static DUMMY_PASSWORD_HASH: OnceLock<std::result::Result<String, String>> = OnceLock::new();

#[derive(Serialize, Deserialize)]
pub struct Claims {
    pub sub: i32,
    pub iat: i64,
    pub nbf: i64,
    pub exp: i64,
    pub jti: String,
}

fn jwt_secret() -> Result<Vec<u8>> {
    let secret = config::required("JWT_SECRET")?;
    validate_secret(&secret, "JWT_SECRET")?;
    Ok(secret.into_bytes())
}

fn previous_jwt_secret() -> Result<Option<Vec<u8>>> {
    match config::optional("JWT_PREVIOUS_SECRET")? {
        Some(secret) => {
            validate_secret(&secret, "JWT_PREVIOUS_SECRET")?;
            if secret.as_bytes() == jwt_secret()?.as_slice() {
                bail!("JWT_PREVIOUS_SECRET must differ from JWT_SECRET");
            }
            Ok(Some(secret.into_bytes()))
        }
        None => Ok(None),
    }
}

fn validate_secret(secret: &str, name: &str) -> Result<()> {
    if secret.len() < 32 || secret == "change-me" {
        bail!("{name} must be at least 32 characters and must not be the development placeholder");
    }
    Ok(())
}

pub fn validate_jwt_secret() -> Result<()> {
    jwt_secret()?;
    previous_jwt_secret()?;
    let ttl_minutes = config::optional("JWT_TTL_MINUTES")?
        .unwrap_or_else(|| "60".to_owned())
        .parse::<i64>()?;
    if !(1..=1440).contains(&ttl_minutes) {
        bail!("JWT_TTL_MINUTES must be between 1 and 1440");
    }
    Ok(())
}

pub fn hash_password(password: &str) -> Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    let params = Params::new(19_456, 2, 1, None).map_err(|e| anyhow::anyhow!(e.to_string()))?;
    let argon2 = Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params);
    Ok(argon2
        .hash_password(password.as_bytes(), &salt)
        .map_err(|e| anyhow::anyhow!(e))?
        .to_string())
}

pub fn validate_password(password: &str) -> Result<()> {
    if password.len() < 12 {
        bail!("password must be at least 12 bytes");
    }
    if password.len() > MAX_PASSWORD_BYTES {
        bail!("password must not exceed {MAX_PASSWORD_BYTES} bytes");
    }
    Ok(())
}

pub(crate) fn dummy_password_hash() -> Result<&'static str> {
    match DUMMY_PASSWORD_HASH.get_or_init(|| {
        let random_password = SaltString::generate(&mut OsRng).to_string();
        hash_password(&random_password).map_err(|error| error.to_string())
    }) {
        Ok(hash) => Ok(hash),
        Err(error) => bail!("failed to initialize dummy password hash: {error}"),
    }
}

pub fn initialize_password_auth() -> Result<()> {
    dummy_password_hash().map(|_| ())
}

pub fn verify_password(hash: &str, password: &str) -> bool {
    let parsed = match PasswordHash::new(hash) {
        Ok(parsed) => parsed,
        Err(_) => return false,
    };
    Argon2::default()
        .verify_password(password.as_bytes(), &parsed)
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::{validate_password, MAX_PASSWORD_BYTES};

    #[test]
    fn password_length_limits_include_both_boundaries() {
        assert!(validate_password(&"a".repeat(12)).is_ok());
        assert!(validate_password(&"a".repeat(MAX_PASSWORD_BYTES)).is_ok());
        assert!(validate_password(&"a".repeat(11)).is_err());
        assert!(validate_password(&"a".repeat(MAX_PASSWORD_BYTES + 1)).is_err());
    }
}

pub fn create_jwt(user_id: i32) -> Result<String> {
    let now = Utc::now().timestamp();
    let ttl_minutes = config::optional("JWT_TTL_MINUTES")?
        .unwrap_or_else(|| "60".to_owned())
        .parse::<i64>()?;
    let claims = Claims {
        sub: user_id,
        iat: now,
        nbf: now,
        exp: (Utc::now() + Duration::minutes(ttl_minutes)).timestamp(),
        jti: SaltString::generate(&mut OsRng).to_string(),
    };
    let mut header = Header::new(Algorithm::HS256);
    header.typ = Some("JWT".to_string());
    Ok(encode(
        &header,
        &claims,
        &EncodingKey::from_secret(&jwt_secret()?),
    )?)
}

pub fn decode_jwt(token: &str) -> Result<Claims> {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.validate_exp = true;
    validation.validate_nbf = true;
    let current_secret = jwt_secret()?;
    match decode::<Claims>(
        token,
        &DecodingKey::from_secret(&current_secret),
        &validation,
    ) {
        Ok(token_data) => Ok(token_data.claims),
        Err(current_error) => {
            if let Some(previous_secret) = previous_jwt_secret()? {
                if let Ok(token_data) = decode::<Claims>(
                    token,
                    &DecodingKey::from_secret(&previous_secret),
                    &validation,
                ) {
                    return Ok(token_data.claims);
                }
            }
            Err(current_error.into())
        }
    }
}
