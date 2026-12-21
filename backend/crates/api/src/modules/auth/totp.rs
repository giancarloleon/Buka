//! Verificación en dos pasos con TOTP (RFC 6238), compatible con Google Authenticator,
//! 1Password, Authy, etc.: HMAC-SHA1, 6 dígitos, periodos de 30 s.
//!
//! - El secreto (20 bytes aleatorios) se guarda cifrado con AES-256-GCM. El id del
//!   usuario va como dato asociado: un secreto copiado a otra fila no se descifra.
//! - Se acepta el periodo actual y uno a cada lado (relojes desajustados ±30 s),
//!   pero nunca uno igual o anterior al último aceptado (un código no vale dos veces).
//! - Los códigos de recuperación tienen 50 bits aleatorios; se guarda su SHA-256
//!   (como los tokens: son aleatorios, no hace falta un hash lento como Argon2).

use aes_gcm::{
    Aes256Gcm, KeyInit, Nonce,
    aead::{Aead, Payload},
};
use hmac::{Hmac, Mac};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::{AppError, AppResult};

pub const ISSUER: &str = "ReservaPro";
const PERIOD_SECS: i64 = 30;
const DIGITS: u32 = 6;
const SECRET_LEN: usize = 20;
const NONCE_LEN: usize = 12;
pub const RECOVERY_CODES: usize = 10;
/// Alfabeto Crockford base32 en minúsculas: sin i, l, o ni u (no se confunden al copiarlos).
const RECOVERY_ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";
const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn internal(what: &str) -> AppError {
    AppError::Internal(format!("totp: {what}").into())
}

fn random<const N: usize>() -> AppResult<[u8; N]> {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).map_err(|e| internal(&format!("getrandom: {e}")))?;
    Ok(bytes)
}

pub fn new_secret() -> AppResult<Vec<u8>> {
    Ok(random::<SECRET_LEN>()?.to_vec())
}

/// Base32 (RFC 4648) sin relleno: el formato que esperan las apps de autenticación.
pub fn base32(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(5) * 8);
    let (mut buffer, mut bits) = (0u32, 0u32);
    for &b in bytes {
        buffer = (buffer << 8) | u32::from(b);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(BASE32_ALPHABET[((buffer >> bits) & 31) as usize] as char);
        }
    }
    if bits > 0 {
        out.push(BASE32_ALPHABET[((buffer << (5 - bits)) & 31) as usize] as char);
    }
    out
}

/// Codifica para un componente de URL todo lo que no sea "unreserved" (RFC 3986).
fn percent_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// URI `otpauth://` que el frontend muestra como QR.
pub fn otpauth_uri(email: &str, secret_b32: &str) -> String {
    format!(
        "otpauth://totp/{ISSUER}:{}?secret={secret_b32}&issuer={ISSUER}&algorithm=SHA1&digits={DIGITS}&period={PERIOD_SECS}",
        percent_encode(email)
    )
}

/// Código del periodo `step` (RFC 4226, truncado dinámico).
pub fn code_at(secret: &[u8], step: i64) -> AppResult<u32> {
    let mut mac = Hmac::<Sha1>::new_from_slice(secret).map_err(|_| internal("clave HMAC"))?;
    mac.update(&step.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = usize::from(digest[digest.len() - 1] & 0x0f);
    let bin = u32::from_be_bytes([
        digest[offset] & 0x7f,
        digest[offset + 1],
        digest[offset + 2],
        digest[offset + 3],
    ]);
    Ok(bin % 10u32.pow(DIGITS))
}

pub fn step_of(unix_secs: i64) -> i64 {
    unix_secs.div_euclid(PERIOD_SECS)
}

/// ¿Es `code` un código TOTP (6 dígitos, se admiten espacios)? Si no, puede ser de recuperación.
pub fn parse_code(code: &str) -> Option<u32> {
    let digits: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    (digits.len() == DIGITS as usize && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// Comprueba `code` en el periodo actual y los contiguos. Devuelve el periodo que
/// coincide, solo si es posterior a `last_step`.
pub fn verify(
    secret: &[u8],
    code: u32,
    unix_secs: i64,
    last_step: Option<i64>,
) -> AppResult<Option<i64>> {
    let now = step_of(unix_secs);
    for step in [now - 1, now, now + 1] {
        if last_step.is_some_and(|last| step <= last) {
            continue;
        }
        // Comparación en tiempo constante: no revela cuántos dígitos acierta.
        let expected = code_at(secret, step)?;
        if subtle::ConstantTimeEq::ct_eq(&expected.to_be_bytes()[..], &code.to_be_bytes()[..])
            .into()
        {
            return Ok(Some(step));
        }
    }
    Ok(None)
}

// --- Cifrado del secreto -------------------------------------------------------

/// Devuelve `nonce || ciphertext` (el nonce es aleatorio y distinto en cada cifrado).
pub fn encrypt_secret(key: &[u8; 32], user_id: Uuid, secret: &[u8]) -> AppResult<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| internal("clave AES"))?;
    let nonce = random::<NONCE_LEN>()?;
    let ciphertext = cipher
        .encrypt(&Nonce::from(nonce), Payload { msg: secret, aad: user_id.as_bytes() })
        .map_err(|_| internal("cifrado"))?;
    let mut out = nonce.to_vec();
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn decrypt_secret(key: &[u8; 32], user_id: Uuid, stored: &[u8]) -> AppResult<Vec<u8>> {
    if stored.len() <= NONCE_LEN {
        return Err(internal("secreto guardado demasiado corto"));
    }
    let (nonce, ciphertext) = stored.split_at(NONCE_LEN);
    let nonce: [u8; NONCE_LEN] = nonce.try_into().map_err(|_| internal("nonce"))?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| internal("clave AES"))?;
    // Falla si la clave cambió o el dato se manipuló (GCM autentica el contenido).
    cipher
        .decrypt(&Nonce::from(nonce), Payload { msg: ciphertext, aad: user_id.as_bytes() })
        .map_err(|_| internal("no se pudo descifrar el secreto TOTP"))
}

// --- Códigos de recuperación -------------------------------------------------

/// Diez códigos `xxxxx-xxxxx` para mostrar una sola vez.
pub fn new_recovery_codes() -> AppResult<Vec<String>> {
    (0..RECOVERY_CODES)
        .map(|_| {
            let bytes = random::<10>()?;
            let chars: String =
                bytes.iter().map(|b| RECOVERY_ALPHABET[usize::from(b & 31)] as char).collect();
            Ok(format!("{}-{}", &chars[..5], &chars[5..]))
        })
        .collect()
}

/// Hash de un código tal como lo escribe el usuario (mayúsculas, guiones y espacios dan igual).
pub fn hash_recovery_code(code: &str) -> Vec<u8> {
    let normalized: String = code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    Sha256::digest(normalized.as_bytes()).to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Vectores del apéndice B del RFC 6238 (SHA-1), truncados a 6 dígitos.
    #[test]
    fn matches_rfc_6238_vectors() {
        let secret = b"12345678901234567890";
        for (time, expected) in [
            (59, 287_082),
            (1_111_111_109, 81_804),
            (1_111_111_111, 50_471),
            (1_234_567_890, 5_924),
            (2_000_000_000, 279_037),
            (20_000_000_000, 353_130),
        ] {
            assert_eq!(code_at(secret, step_of(time)).unwrap(), expected, "t={time}");
        }
    }

    #[test]
    fn base32_matches_rfc_4648() {
        assert_eq!(base32(b""), "");
        assert_eq!(base32(b"f"), "MY");
        assert_eq!(base32(b"foobar"), "MZXW6YTBOI");
        assert_eq!(base32(&[0u8; 20]).len(), 32);
    }

    #[test]
    fn accepts_adjacent_steps_but_never_replays() {
        let secret = b"12345678901234567890";
        let now = 1_111_111_111;
        let code = code_at(secret, step_of(now)).unwrap();
        let step = verify(secret, code, now, None).unwrap().expect("válido");
        assert_eq!(step, step_of(now));
        assert_eq!(verify(secret, code, now, Some(step)).unwrap(), None, "reutilizado");
        // 30 s tarde (reloj del móvil atrasado) sigue valiendo; 90 s, no.
        assert!(verify(secret, code, now + 30, None).unwrap().is_some());
        assert!(verify(secret, code, now + 90, None).unwrap().is_none());
        assert!(verify(secret, (code + 1) % 1_000_000, now, None).unwrap().is_none());
    }

    #[test]
    fn parses_only_six_digit_codes() {
        assert_eq!(parse_code("123 456"), Some(123_456));
        assert_eq!(parse_code("012345"), Some(12_345));
        assert_eq!(parse_code("12345"), None);
        assert_eq!(parse_code("abcde-fghjk"), None);
    }

    #[test]
    fn secret_round_trips_and_is_bound_to_the_user() {
        let key = [7u8; 32];
        let user = Uuid::now_v7();
        let secret = new_secret().unwrap();
        let stored = encrypt_secret(&key, user, &secret).unwrap();
        assert_ne!(stored, encrypt_secret(&key, user, &secret).unwrap(), "nonce aleatorio");
        assert_eq!(decrypt_secret(&key, user, &stored).unwrap(), secret);
        assert!(decrypt_secret(&key, Uuid::now_v7(), &stored).is_err(), "otro usuario");
        assert!(decrypt_secret(&[8u8; 32], user, &stored).is_err(), "otra clave");
    }

    #[test]
    fn recovery_codes_are_unique_and_forgiving_to_type() {
        let codes = new_recovery_codes().unwrap();
        assert_eq!(codes.len(), RECOVERY_CODES);
        assert_eq!(codes[0].len(), 11);
        let unique: std::collections::HashSet<_> = codes.iter().collect();
        assert_eq!(unique.len(), RECOVERY_CODES);
        assert_eq!(hash_recovery_code("ABCDE-12345"), hash_recovery_code(" abcde12345 "));
    }

    #[test]
    fn otpauth_uri_escapes_the_email() {
        let uri = otpauth_uri("ana+bar@example.com", "MZXW6YTBOI");
        assert!(
            uri.starts_with("otpauth://totp/ReservaPro:ana%2Bbar%40example.com?secret=MZXW6YTBOI")
        );
    }
}
