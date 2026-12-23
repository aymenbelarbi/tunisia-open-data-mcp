//! Reading and checking a JWT access token (RFC 7515, RFC 7519, RFC 9068).
//!
//! Signatures are checked by `aws-lc-rs`, the library the TLS stack already uses. What is
//! here is the part a library cannot decide: which key may check which token, and what the
//! claims must say.
//!
//! The order is: the shape of the token, its algorithm, the key, the signature, and only
//! then the claims. Until the signature holds, a claim is only somebody's text.

use std::collections::BTreeSet;
use std::time::{SystemTime, UNIX_EPOCH};

use aws_lc_rs::signature::{self, RsaPublicKeyComponents, UnparsedPublicKey};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;

use crate::auth::AuthFailure;

/// The largest token read, in bytes.
pub(crate) const MAXIMUM_TOKEN_BYTES: usize = 8 * 1024;
/// How far the issuer's clock may be from this one, in seconds.
const LEEWAY_SECONDS: f64 = 60.0;
/// The smallest RSA modulus accepted, in bytes (2048 bits).
const MINIMUM_MODULUS_BYTES: usize = 256;

/// Why a token was refused. This is all the caller and the log are told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenProblem {
    /// `exp` has passed.
    Expired,
    /// `nbf` or `iat` is in the future.
    NotYetValid,
    /// `iss` is not the configured issuer.
    WrongIssuer,
    /// `aud` is absent or does not name this server.
    WrongAudience,
    /// The signature does not hold.
    BadSignature,
    /// No key of the issuer fits the token.
    UnknownKey,
    /// Not a JWT this server reads: its size, its shape, its algorithm or a claim's type.
    Malformed,
}

impl TokenProblem {
    /// The class, for a log field and a counter.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Expired => "token_expired",
            Self::NotYetValid => "token_not_yet_valid",
            Self::WrongIssuer => "token_wrong_issuer",
            Self::WrongAudience => "token_wrong_audience",
            Self::BadSignature => "token_bad_signature",
            Self::UnknownKey => "token_unknown_key",
            Self::Malformed => "token_malformed",
        }
    }

    /// The class, for the caller. Never a value from the token.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Expired => "the token has expired",
            Self::NotYetValid => "the token is not yet valid",
            Self::WrongIssuer => "the token has the wrong issuer",
            Self::WrongAudience => "the token has the wrong audience",
            Self::BadSignature => "the token has a bad signature",
            Self::UnknownKey => "the token was signed with an unknown key",
            Self::Malformed => "the token is malformed",
        }
    }
}

impl From<TokenProblem> for AuthFailure {
    fn from(problem: TokenProblem) -> Self {
        Self::Token(problem)
    }
}

/// The signature algorithms accepted. `none` and the HMAC family have no member here, so no
/// token can ask for them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Algorithm {
    Rs256,
    Rs384,
    Rs512,
    Ps256,
    Ps384,
    Ps512,
    Es256,
    Es384,
    EdDsa,
}

impl Algorithm {
    /// Exactly as RFC 7518 and RFC 8037 spell them; the names are case-sensitive.
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "RS256" => Self::Rs256,
            "RS384" => Self::Rs384,
            "RS512" => Self::Rs512,
            "PS256" => Self::Ps256,
            "PS384" => Self::Ps384,
            "PS512" => Self::Ps512,
            "ES256" => Self::Es256,
            "ES384" => Self::Es384,
            "EdDSA" => Self::EdDsa,
            _ => return None,
        })
    }
}

#[derive(Deserialize)]
struct Header {
    alg: String,
    #[serde(default)]
    kid: Option<String>,
    /// Extensions the reader must understand (RFC 7515 section 4.1.11). None is.
    #[serde(default)]
    crit: Option<serde::de::IgnoredAny>,
}

/// A token taken apart, with nothing about it checked but its form.
pub(crate) struct Parsed<'t> {
    algorithm: Algorithm,
    kid: Option<String>,
    /// What was signed: the header and the claims as they were sent.
    signed: &'t str,
    claims: Vec<u8>,
    signature: Vec<u8>,
}

impl<'t> Parsed<'t> {
    /// Take a compact token apart.
    pub(crate) fn read(token: &'t str) -> Result<Self, TokenProblem> {
        const BAD: TokenProblem = TokenProblem::Malformed;
        if token.len() > MAXIMUM_TOKEN_BYTES {
            return Err(BAD);
        }
        let (signed, signature) = token.rsplit_once('.').ok_or(BAD)?;
        // A second dot in either part is outside the base64url alphabet, so a token of more
        // than three parts fails to decode.
        let (header, claims) = signed.split_once('.').ok_or(BAD)?;
        let decode = |part: &str| URL_SAFE_NO_PAD.decode(part).map_err(|_| BAD);
        let header: Header = serde_json::from_slice(&decode(header)?).map_err(|_| BAD)?;
        if header.crit.is_some() {
            return Err(BAD);
        }
        Ok(Self {
            algorithm: Algorithm::from_name(&header.alg).ok_or(BAD)?,
            kid: header.kid,
            signed,
            claims: decode(claims)?,
            signature: decode(signature)?,
        })
    }

    /// Check the signature with the key of `keys` that fits, and read the claims.
    pub(crate) fn verify(&self, keys: &KeySet) -> Result<Claims, TokenProblem> {
        let key = keys.choose(self).ok_or(TokenProblem::UnknownKey)?;
        if !key.verifies(self.algorithm, self.signed.as_bytes(), &self.signature) {
            return Err(TokenProblem::BadSignature);
        }
        serde_json::from_slice(&self.claims).map_err(|_| TokenProblem::Malformed)
    }

    /// Whether the token names a key that `keys` does not hold: the sign of a rotation.
    pub(crate) fn names_a_key_missing_from(&self, keys: &KeySet) -> bool {
        self.kid
            .as_deref()
            .is_some_and(|kid| !keys.0.iter().any(|key| key.kid.as_deref() == Some(kid)))
    }
}

/// One text or a list of them.
#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

/// The claims this server reads.
#[derive(Deserialize)]
pub(crate) struct Claims {
    #[serde(default)]
    iss: String,
    #[serde(default)]
    sub: String,
    #[serde(default)]
    aud: Option<OneOrMany>,
    /// Required: a token without an end is refused.
    exp: f64,
    #[serde(default)]
    nbf: Option<f64>,
    #[serde(default)]
    iat: Option<f64>,
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    scp: Option<OneOrMany>,
    #[serde(default)]
    client_id: Option<String>,
    #[serde(default)]
    azp: Option<String>,
}

impl Claims {
    /// Check who issued the token, for whom, and when. `resource` is in its canonical form,
    /// and each audience is brought to it; the issuer is compared as it is.
    pub(crate) fn check(&self, issuer: &str, resource: &str, now: f64) -> Result<(), TokenProblem> {
        if self.iss != issuer {
            return Err(TokenProblem::WrongIssuer);
        }
        let is_us = |audience: &String| super::canonical_uri(audience) == resource;
        let for_us = match &self.aud {
            Some(OneOrMany::One(audience)) => is_us(audience),
            Some(OneOrMany::Many(audiences)) => audiences.iter().any(is_us),
            None => false,
        };
        if !for_us {
            return Err(TokenProblem::WrongAudience);
        }
        if self.exp + LEEWAY_SECONDS <= now {
            return Err(TokenProblem::Expired);
        }
        if [self.nbf, self.iat]
            .into_iter()
            .flatten()
            .any(|from| from > now + LEEWAY_SECONDS)
        {
            return Err(TokenProblem::NotYetValid);
        }
        Ok(())
    }

    /// The scopes the token holds, from `scope` or `scp`.
    pub(crate) fn scopes(&self) -> BTreeSet<&str> {
        let mut held = self
            .scope
            .as_deref()
            .map(super::split_scopes)
            .unwrap_or_default();
        match &self.scp {
            Some(OneOrMany::One(list)) => held.extend(super::split_scopes(list)),
            Some(OneOrMany::Many(list)) => held.extend(list.iter().map(String::as_str)),
            None => {}
        }
        held
    }

    pub(crate) fn issuer(&self) -> &str {
        &self.iss
    }

    pub(crate) fn subject(&self) -> &str {
        &self.sub
    }

    /// The client the token was issued to, under either name it goes by.
    pub(crate) fn client(&self) -> Option<&str> {
        self.client_id.as_deref().or(self.azp.as_deref())
    }
}

/// The time now, as a token writes it.
pub(crate) fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |since| since.as_secs_f64())
}

/// A key as RFC 7517 writes it, with the members read here.
#[derive(Deserialize)]
struct Jwk {
    kty: String,
    #[serde(default)]
    kid: Option<String>,
    #[serde(default)]
    alg: Option<String>,
    #[serde(default, rename = "use")]
    usage: Option<String>,
    #[serde(default)]
    key_ops: Option<Vec<String>>,
    #[serde(default)]
    crv: Option<String>,
    #[serde(default)]
    n: Option<String>,
    #[serde(default)]
    e: Option<String>,
    #[serde(default)]
    x: Option<String>,
    #[serde(default)]
    y: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum Material {
    Rsa {
        n: Vec<u8>,
        e: Vec<u8>,
    },
    /// An uncompressed point.
    P256(Vec<u8>),
    /// An uncompressed point.
    P384(Vec<u8>),
    Ed25519(Vec<u8>),
}

/// One key that can check a signature.
#[derive(Debug, PartialEq, Eq)]
struct Key {
    kid: Option<String>,
    /// The one algorithm the key is declared for, when it is declared for one.
    only_for: Option<Algorithm>,
    material: Material,
}

impl Key {
    /// `None` for a key that cannot check any token accepted here: another type or curve,
    /// one for encryption, or one that does not decode.
    fn from_jwk(jwk: Jwk) -> Option<Self> {
        if jwk.usage.is_some_and(|usage| usage != "sig") {
            return None;
        }
        if jwk
            .key_ops
            .is_some_and(|operations| !operations.iter().any(|o| o == "verify"))
        {
            return None;
        }
        let only_for = match &jwk.alg {
            Some(name) => Some(Algorithm::from_name(name)?),
            None => None,
        };
        let part = |member: Option<String>| URL_SAFE_NO_PAD.decode(member?).ok();
        let point = |length: usize, x: Option<String>, y: Option<String>| {
            let (x, y) = (part(x)?, part(y)?);
            (x.len() == length && y.len() == length)
                .then(|| [&[4_u8][..], x.as_slice(), y.as_slice()].concat())
        };
        let material = match (jwk.kty.as_str(), jwk.crv.as_deref()) {
            ("RSA", _) => {
                let (n, e) = (unsigned(part(jwk.n)?), unsigned(part(jwk.e)?));
                if n.len() < MINIMUM_MODULUS_BYTES || e.is_empty() {
                    return None;
                }
                Material::Rsa { n, e }
            }
            ("EC", Some("P-256")) => Material::P256(point(32, jwk.x, jwk.y)?),
            ("EC", Some("P-384")) => Material::P384(point(48, jwk.x, jwk.y)?),
            ("OKP", Some("Ed25519")) => Material::Ed25519(part(jwk.x).filter(|x| x.len() == 32)?),
            _ => return None,
        };
        let key = Self {
            kid: jwk.kid,
            only_for,
            material,
        };
        // Declared for an algorithm its own type cannot do.
        if key.only_for.is_some_and(|algorithm| !key.fits(algorithm)) {
            return None;
        }
        Some(key)
    }

    /// Whether this key may check a signature made with `algorithm`.
    fn fits(&self, algorithm: Algorithm) -> bool {
        use Algorithm as A;
        let by_type = match self.material {
            Material::Rsa { .. } => matches!(
                algorithm,
                A::Rs256 | A::Rs384 | A::Rs512 | A::Ps256 | A::Ps384 | A::Ps512
            ),
            Material::P256(_) => algorithm == A::Es256,
            Material::P384(_) => algorithm == A::Es384,
            Material::Ed25519(_) => algorithm == A::EdDsa,
        };
        by_type && self.only_for.is_none_or(|only| only == algorithm)
    }

    fn verifies(&self, algorithm: Algorithm, message: &[u8], signature: &[u8]) -> bool {
        use Algorithm as A;
        let rsa = |parameters| match &self.material {
            Material::Rsa { n, e } => RsaPublicKeyComponents { n, e }
                .verify(parameters, message, signature)
                .is_ok(),
            _ => false,
        };
        let point = |parameters: &'static dyn signature::VerificationAlgorithm| match &self.material
        {
            Material::P256(key) | Material::P384(key) | Material::Ed25519(key) => {
                UnparsedPublicKey::new(parameters, key)
                    .verify(message, signature)
                    .is_ok()
            }
            Material::Rsa { .. } => false,
        };
        match algorithm {
            A::Rs256 => rsa(&signature::RSA_PKCS1_2048_8192_SHA256),
            A::Rs384 => rsa(&signature::RSA_PKCS1_2048_8192_SHA384),
            A::Rs512 => rsa(&signature::RSA_PKCS1_2048_8192_SHA512),
            A::Ps256 => rsa(&signature::RSA_PSS_2048_8192_SHA256),
            A::Ps384 => rsa(&signature::RSA_PSS_2048_8192_SHA384),
            A::Ps512 => rsa(&signature::RSA_PSS_2048_8192_SHA512),
            A::Es256 => point(&signature::ECDSA_P256_SHA256_FIXED),
            A::Es384 => point(&signature::ECDSA_P384_SHA384_FIXED),
            A::EdDsa => point(&signature::ED25519),
        }
    }
}

/// A big-endian number without the leading zeros some issuers write.
fn unsigned(bytes: Vec<u8>) -> Vec<u8> {
    bytes.into_iter().skip_while(|byte| *byte == 0).collect()
}

/// The issuer's keys that can check a token.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct KeySet(Vec<Key>);

impl KeySet {
    /// Read a JWK set. A key of a kind not used here is left out, as RFC 7517 section 5
    /// asks. `None` when the text is not a key set or holds no usable key.
    pub(crate) fn read(text: &[u8]) -> Option<Self> {
        #[derive(Deserialize)]
        struct Document {
            keys: Vec<serde_json::Value>,
        }
        let document: Document = serde_json::from_slice(text).ok()?;
        let keys: Vec<Key> = document
            .keys
            .into_iter()
            .filter_map(|key| serde_json::from_value(key).ok())
            .filter_map(Key::from_jwk)
            .collect();
        (!keys.is_empty()).then_some(Self(keys))
    }

    /// How many keys it holds.
    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// The key for a token: the one with its `kid`, or, for a token that names none, the
    /// only one that fits its algorithm.
    fn choose(&self, token: &Parsed<'_>) -> Option<&Key> {
        let mut fitting = self
            .0
            .iter()
            .filter(|key| token.kid.is_none() || key.kid == token.kid)
            .filter(|key| key.fits(token.algorithm));
        let first = fitting.next()?;
        // Two keys that fit are a guess, whether the token names none or the set repeats a
        // name.
        fitting.next().is_none().then_some(first)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

    use aws_lc_rs::rand::SystemRandom;
    use aws_lc_rs::rsa::KeySize;
    use aws_lc_rs::signature::{EcdsaKeyPair, Ed25519KeyPair, KeyPair as _, RsaKeyPair};
    use serde_json::{Value, json};

    use super::*;

    fn b64(bytes: &[u8]) -> String {
        URL_SAFE_NO_PAD.encode(bytes)
    }

    fn unsigned_token(header: &Value) -> String {
        format!(
            "{}.{}",
            b64(header.to_string().as_bytes()),
            b64(json!({"exp": 1}).to_string().as_bytes())
        )
    }

    fn set(keys: &[Value]) -> Option<KeySet> {
        KeySet::read(json!({"keys": keys}).to_string().as_bytes())
    }

    /// Every algorithm accepted, with a signature made by the key type it names, and the
    /// same signature refused once the message changes.
    #[test]
    fn each_algorithm_verifies_its_own_signature_and_no_other_message() {
        let random = SystemRandom::new();
        let rsa = RsaKeyPair::generate(KeySize::Rsa2048).unwrap();
        // The DER of a 2048-bit key (RFC 8017 appendix A.1.1): eight bytes, the modulus with
        // a leading zero, which is dropped on reading, two bytes, the exponent.
        let der = rsa.public_key().as_ref();
        let rsa_jwk = json!({
            "kty": "RSA",
            "n": b64(der.get(8..265).unwrap()),
            "e": b64(der.get(267..).unwrap()),
        });
        let p256 = EcdsaKeyPair::generate(&signature::ECDSA_P256_SHA256_FIXED_SIGNING).unwrap();
        let p384 = EcdsaKeyPair::generate(&signature::ECDSA_P384_SHA384_FIXED_SIGNING).unwrap();
        let ed = Ed25519KeyPair::generate().unwrap();
        let ec_jwk = |pair: &EcdsaKeyPair, curve: &str, length: usize| {
            let point = pair.public_key().as_ref();
            json!({
                "kty": "EC", "crv": curve,
                "x": b64(point.get(1..=length).unwrap()),
                "y": b64(point.get(length + 1..).unwrap()),
            })
        };
        let rsa_sign = |encoding: &'static dyn signature::RsaEncoding, message: &[u8]| {
            let mut out = vec![0; rsa.public_modulus_len()];
            rsa.sign(encoding, &random, message, &mut out).unwrap();
            out
        };
        let encodings: [(&str, &'static dyn signature::RsaEncoding); 6] = [
            ("RS256", &signature::RSA_PKCS1_SHA256),
            ("RS384", &signature::RSA_PKCS1_SHA384),
            ("RS512", &signature::RSA_PKCS1_SHA512),
            ("PS256", &signature::RSA_PSS_SHA256),
            ("PS384", &signature::RSA_PSS_SHA384),
            ("PS512", &signature::RSA_PSS_SHA512),
        ];
        let mut cases: Vec<(&str, Value, Vec<u8>)> = Vec::new();
        let message = |name: &str| unsigned_token(&json!({"alg": name}));
        for (name, encoding) in encodings {
            cases.push((
                name,
                rsa_jwk.clone(),
                rsa_sign(encoding, message(name).as_bytes()),
            ));
        }
        for (name, pair, curve, length) in
            [("ES256", &p256, "P-256", 32), ("ES384", &p384, "P-384", 48)]
        {
            let signed = pair.sign(&random, message(name).as_bytes()).unwrap();
            cases.push((name, ec_jwk(pair, curve, length), signed.as_ref().to_vec()));
        }
        cases.push((
            "EdDSA",
            json!({"kty": "OKP", "crv": "Ed25519", "x": b64(ed.public_key().as_ref())}),
            ed.sign(message("EdDSA").as_bytes()).as_ref().to_vec(),
        ));
        for (name, jwk, signature) in cases {
            let keys = set(&[jwk]).expect(name);
            let token = format!("{}.{}", message(name), b64(&signature));
            assert!(
                Parsed::read(&token).unwrap().verify(&keys).is_ok(),
                "{name} was refused"
            );
            let other = format!(
                "{}.{}",
                unsigned_token(&json!({"alg": name, "typ": "JWT"})),
                b64(&signature)
            );
            assert_eq!(
                Parsed::read(&other).unwrap().verify(&keys).err(),
                Some(TokenProblem::BadSignature),
                "{name}"
            );
        }
    }

    #[test]
    fn an_algorithm_that_is_not_on_the_list_is_malformed() {
        for name in [
            "none", "None", "NONE", "", "HS256", "HS384", "HS512", "rs256", "ES512", "ES256K",
        ] {
            let token = format!("{}.AAAA", unsigned_token(&json!({"alg": name})));
            assert_eq!(
                Parsed::read(&token).err(),
                Some(TokenProblem::Malformed),
                "{name}"
            );
        }
    }

    #[test]
    fn a_token_of_another_shape_is_malformed() {
        let good = unsigned_token(&json!({"alg": "RS256"}));
        assert!(Parsed::read(&format!("{good}.AAAA")).is_ok());
        for bad in [
            String::new(),
            "opaque".to_owned(),
            good.clone(),
            format!("{good}.AAAA.AAAA"),
            format!("{good}.A A"),
            format!("{good}.AAA="),
            format!("{}.e30.AAAA", b64(b"not json")),
            format!("{}.AAAA", unsigned_token(&json!({"kid": "a"}))),
            format!(
                "{}.AAAA",
                unsigned_token(&json!({"alg": "RS256", "crit": ["b64"], "b64": false}))
            ),
            format!("{}.e30.AAAA", b64(br#"{"alg":"RS256","alg":"ES256"}"#)),
        ] {
            assert_eq!(
                Parsed::read(&bad).err(),
                Some(TokenProblem::Malformed),
                "{bad}"
            );
        }
        let long = format!("{good}.{}", "A".repeat(MAXIMUM_TOKEN_BYTES));
        assert_eq!(Parsed::read(&long).err(), Some(TokenProblem::Malformed));
    }

    fn ed_jwk(byte: u8, extra: &Value) -> Value {
        let mut jwk = json!({"kty": "OKP", "crv": "Ed25519", "x": b64(&[byte; 32])});
        jwk.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        jwk
    }

    #[test]
    fn a_key_that_cannot_check_a_token_is_left_out() {
        for bad in [
            json!({"kty": "oct", "k": "AAAA"}),
            json!({"kty": "EC", "crv": "P-521", "x": "AA", "y": "AA"}),
            json!({"kty": "EC", "crv": "P-256", "x": "AA", "y": "AA"}),
            // 1024 bits.
            json!({"kty": "RSA", "n": b64(&[0xff; 128]), "e": "AQAB"}),
            json!({"kid": "no type"}),
            ed_jwk(1, &json!({"use": "enc"})),
            ed_jwk(1, &json!({"key_ops": ["sign"]})),
            ed_jwk(1, &json!({"alg": "RS256"})),
            ed_jwk(1, &json!({"alg": "HS256"})),
        ] {
            assert_eq!(set(std::slice::from_ref(&bad)), None, "{bad}");
            let beside = set(&[bad, ed_jwk(2, &json!({}))]).expect("the good one stays");
            assert_eq!(beside.len(), 1);
        }
        assert_eq!(KeySet::read(b"<html>"), None);
        assert_eq!(KeySet::read(br#"{"keys":[]}"#), None);
        assert!(
            set(&[ed_jwk(
                1,
                &json!({"use": "sig", "alg": "EdDSA", "key_ops": ["verify"]})
            )])
            .is_some()
        );
    }

    #[test]
    fn the_key_is_chosen_by_name_or_only_when_there_is_no_choice() {
        let chosen = |keys: &[Value], header: Value| {
            let token = format!("{}.AAAA", unsigned_token(&header));
            let keys = set(keys).unwrap();
            keys.choose(&Parsed::read(&token).unwrap())
                .map(|key| key.kid.clone())
        };
        let a = ed_jwk(1, &json!({"kid": "a"}));
        let b = ed_jwk(2, &json!({"kid": "b"}));
        let rsa = json!({"kty": "RSA", "kid": "r", "n": b64(&[0xff; 256]), "e": "AQAB"});
        let both = [a.clone(), b];
        let name = |kid: &str| Some(Some(kid.to_owned()));
        assert_eq!(
            chosen(&both, json!({"alg": "EdDSA", "kid": "b"})),
            name("b")
        );
        assert_eq!(chosen(&both, json!({"alg": "EdDSA", "kid": "c"})), None);
        // Named, but of the wrong type.
        assert_eq!(chosen(&both, json!({"alg": "RS256", "kid": "a"})), None);
        // Not named: two fit, then one does.
        assert_eq!(chosen(&both, json!({"alg": "EdDSA"})), None);
        assert_eq!(chosen(&[a, rsa], json!({"alg": "EdDSA"})), name("a"));
    }

    fn claims(value: Value) -> Claims {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn the_clocks_may_differ_by_a_minute_and_no_more() {
        let check = |exp: f64, nbf: f64, iat: f64| {
            claims(json!({"iss": "i", "aud": ["x", "r"], "exp": exp, "nbf": nbf, "iat": iat}))
                .check("i", "r", 1000.0)
        };
        assert_eq!(check(941.0, 1060.0, 1060.0), Ok(()));
        assert_eq!(check(940.0, 0.0, 0.0), Err(TokenProblem::Expired));
        assert_eq!(check(2000.0, 1061.0, 0.0), Err(TokenProblem::NotYetValid));
        assert_eq!(check(2000.0, 0.0, 1061.0), Err(TokenProblem::NotYetValid));
    }

    #[test]
    fn the_issuer_is_compared_exactly_and_the_audience_in_its_canonical_form() {
        let check = |body: Value| claims(body).check("https://i", "https://r/mcp", 0.0);
        let ok = json!({"iss": "https://i", "aud": "https://r/mcp", "exp": 1});
        assert_eq!(check(ok.clone()), Ok(()));
        for audience in ["https://r/mcp/", "HTTPS://R/mcp"] {
            let body = json!({"iss": "https://i", "aud": audience, "exp": 1});
            assert_eq!(check(body), Ok(()), "{audience}");
        }
        for (member, value, problem) in [
            ("iss", json!("https://i/"), TokenProblem::WrongIssuer),
            ("aud", json!("https://r"), TokenProblem::WrongAudience),
            ("iss", json!("HTTPS://i"), TokenProblem::WrongIssuer),
            ("aud", json!("https://r/MCP"), TokenProblem::WrongAudience),
            ("aud", json!([]), TokenProblem::WrongAudience),
            ("aud", Value::Null, TokenProblem::WrongAudience),
        ] {
            let mut body = ok.clone();
            body.as_object_mut()
                .unwrap()
                .insert(member.to_owned(), value);
            assert_eq!(check(body.clone()), Err(problem), "{body}");
        }
        let no_end = json!({"iss": "https://i", "aud": "https://r/mcp"});
        assert!(serde_json::from_value::<Claims>(no_end).is_err());
    }

    #[test]
    fn scopes_are_read_from_either_claim() {
        for body in [
            json!({"exp": 1, "scope": "a b"}),
            json!({"exp": 1, "scp": "a b"}),
            json!({"exp": 1, "scp": ["a", "b"]}),
        ] {
            assert_eq!(claims(body).scopes(), BTreeSet::from(["a", "b"]));
        }
        assert!(claims(json!({"exp": 1})).scopes().is_empty());
    }
}
