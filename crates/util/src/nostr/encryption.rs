//! Recognizing content encrypted with NIP-04 or NIP-44.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;

/// Whether content is a NIP-04 or NIP-44 v2 encrypted payload rather than plain content.
pub fn is_encrypted(content: &str) -> bool {
    if let Some((ciphertext, iv)) = content.split_once("?iv=") {
        return match (BASE64.decode(ciphertext), BASE64.decode(iv)) {
            (Ok(ciphertext), Ok(iv)) => {
                !ciphertext.is_empty() && ciphertext.len().is_multiple_of(16) && iv.len() == 16
            }
            _ => false,
        };
    }
    BASE64
        .decode(content)
        .is_ok_and(|payload| payload.len() >= 99 && payload[0] == 2)
}

#[cfg(test)]
mod tests {
    use coracle_lib::keys::SecretKey;

    use super::*;

    #[test]
    fn a_nip44_payload_is_encrypted() {
        let sender = SecretKey::generate();
        let recipient = SecretKey::generate().public_key();
        let payload = sender.nip44_encrypt(&recipient, "hello").unwrap();
        assert!(is_encrypted(&payload));
    }

    #[test]
    fn a_nip04_payload_is_encrypted() {
        let payload = format!("{}?iv={}", BASE64.encode([1; 32]), BASE64.encode([2; 16]));
        assert!(is_encrypted(&payload));
    }

    #[test]
    fn plain_content_is_not_encrypted() {
        assert!(!is_encrypted("hello"));
        assert!(!is_encrypted("what?iv=this"));
        assert!(!is_encrypted("aGk="));
    }
}
