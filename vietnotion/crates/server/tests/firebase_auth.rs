mod support;

use std::{
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use jsonwebtoken::{encode, Algorithm, DecodingKey, EncodingKey, Header};
use rsa::{
    pkcs1::{EncodeRsaPrivateKey, EncodeRsaPublicKey},
    pkcs8::LineEnding,
    RsaPrivateKey,
};
use serde_json::{json, Value};
use vietnotion_server::{
    auth::{AuthProvider, FirebaseAuthProvider, SigningKeys},
    ApiError,
};

const PROJECT: &str = "vietnotion-test";

struct TestKeys {
    kid: &'static str,
    public: DecodingKey,
}

#[axum::async_trait]
impl SigningKeys for TestKeys {
    async fn key(&self, kid: &str) -> Result<DecodingKey, ApiError> {
        if kid == self.kid {
            Ok(self.public.clone())
        } else {
            Err(ApiError::Unauthorized)
        }
    }
}

struct Signer {
    private: EncodingKey,
    keys: Arc<TestKeys>,
}

fn new_signer() -> Signer {
    let private = RsaPrivateKey::new(&mut rand::thread_rng(), 2048).unwrap();
    let private_pem = private.to_pkcs1_pem(LineEnding::LF).unwrap();
    let public_pem = private
        .to_public_key()
        .to_pkcs1_pem(LineEnding::LF)
        .unwrap();
    Signer {
        private: EncodingKey::from_rsa_pem(private_pem.as_bytes()).unwrap(),
        keys: Arc::new(TestKeys {
            kid: "k1",
            public: DecodingKey::from_rsa_pem(public_pem.as_bytes()).unwrap(),
        }),
    }
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() as i64
}

fn claims(email: &str) -> Value {
    json!({
        "iss": format!("https://securetoken.google.com/{PROJECT}"),
        "aud": PROJECT,
        "sub": "uid-123",
        "iat": now() - 10,
        "exp": now() + 3600,
        "auth_time": now() - 10,
        "email": email,
        "email_verified": true,
    })
}

fn sign(signer: &Signer, kid: &str, claims: &Value) -> String {
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(kid.to_string());
    encode(&header, claims, &signer.private).unwrap()
}

#[tokio::test]
async fn firebase_login_opens_a_session_keyed_by_verified_email() {
    support::with_database(|pool| async move {
        let signer = new_signer();
        let provider =
            FirebaseAuthProvider::new(pool.clone(), PROJECT, signer.keys.clone());

        let token = sign(&signer, "k1", &claims("  An.Nguyen@Example.com "));
        let session = provider.login(&token).await.unwrap();
        let user = provider.current_user(&session).await.unwrap();
        let subject: String = sqlx::query_scalar("SELECT subject FROM users WHERE id = $1")
            .bind(user)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(subject, "an.nguyen@example.com");

        // Đăng nhập lại cùng email: cùng tài khoản, phiên mới.
        let again = provider.login(&token).await.unwrap();
        assert_ne!(again, session);
        assert_eq!(provider.current_user(&again).await.unwrap(), user);

        provider.logout(&session).await.unwrap();
        assert!(matches!(
            provider.current_user(&session).await,
            Err(ApiError::Unauthorized)
        ));
        assert_eq!(provider.current_user(&again).await.unwrap(), user);
    })
    .await;
}

#[tokio::test]
async fn firebase_login_rejects_tokens_that_do_not_prove_who_you_are() {
    support::with_database(|pool| async move {
        let signer = new_signer();
        // Kẻ giả mạo tự sinh khóa riêng rồi gắn đúng kid của Google.
        let other = new_signer();
        let provider =
            FirebaseAuthProvider::new(pool.clone(), PROJECT, signer.keys.clone());

        let mut cases: Vec<(&str, String)> = Vec::new();
        let mut c = claims("a@example.com");
        c["aud"] = json!("someone-else");
        cases.push(("dự án khác", sign(&signer, "k1", &c)));
        let mut c = claims("a@example.com");
        c["iss"] = json!("https://securetoken.google.com/someone-else");
        cases.push(("bên phát hành khác", sign(&signer, "k1", &c)));
        let mut c = claims("a@example.com");
        c["exp"] = json!(now() - 3600);
        c["iat"] = json!(now() - 7200);
        cases.push(("hết hạn", sign(&signer, "k1", &c)));
        let mut c = claims("a@example.com");
        c["email_verified"] = json!(false);
        cases.push(("email chưa xác minh", sign(&signer, "k1", &c)));
        let mut c = claims("a@example.com");
        c.as_object_mut().unwrap().remove("email");
        cases.push(("không có email", sign(&signer, "k1", &c)));
        cases.push(("khóa lạ", sign(&signer, "k2", &claims("a@example.com"))));
        cases.push((
            "ký bằng khóa khác cùng kid",
            sign(&other, "k1", &claims("a@example.com")),
        ));
        let mut c = claims("a@example.com");
        c["sub"] = json!("");
        cases.push(("sub rỗng", sign(&signer, "k1", &c)));
        cases.push(("không phải JWT", "An".to_string()));
        let hs = encode(
            &Header::new(Algorithm::HS256),
            &claims("a@example.com"),
            &EncodingKey::from_secret(b"secret"),
        )
        .unwrap();
        cases.push(("HS256", hs));

        for (why, token) in cases {
            assert!(
                matches!(provider.login(&token).await, Err(ApiError::Unauthorized)),
                "phải từ chối token {why}"
            );
        }
        let users: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(users, 0, "token bị từ chối không được tạo tài khoản");
    })
    .await;
}
